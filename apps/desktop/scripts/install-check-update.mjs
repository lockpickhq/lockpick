// SPDX-License-Identifier: AGPL-3.0-only
// The app's own updater, end to end, on a clean Windows runner: an old build
// that trusts a throwaway key, and this machine answering as github.com with a
// latest.json made by packaging/updater-sign.sh. A tampered package must be
// refused; the signed one must install, restart and keep the data. Changes the
// machine it runs on: CI only.
//
//   node scripts/install-check-update.mjs <old-setup.exe> <dist> <command|button> <out-dir>
//
// "command" calls the Rust commands (0.3.1 has no install button); "button"
// uses the window.
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { createServer } from "node:https";
import { join, resolve } from "node:path";
import { chromium } from "playwright-core";

if (process.env.CI !== "true") throw new Error("install-check-update changes the machine: it only runs in CI");
const [oldSetup, dist, drive, out] = process.argv.slice(2);
mkdirSync(out, { recursive: true });

const env = process.env;
const exe = join(env.LOCALAPPDATA, "Lockpick", "lockpick-desktop.exe");
const data = join(env.APPDATA, "com.getlockpick.desktop");
const PORT = 9222;
const SETUP = "lockpick-desktop-windows-x64-setup.exe";
const rows = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ps = (script) => execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8" }).trim();
const version = () => ps("(Get-ItemProperty HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* | Where-Object DisplayName -eq Lockpick).DisplayVersion");

function must(ok, why) {
  if (!ok) throw new Error(why);
}

async function row(name, fn) {
  try {
    const note = (await fn()) ?? "";
    rows.push({ name, ok: true, note });
    console.log(`PASS ${name} ${note}`);
  } catch (e) {
    rows.push({ name, ok: false, note: String(e.message ?? e).split("\n")[0] });
    console.log(`FAIL ${name}\n${e.stack ?? e}`);
  }
}

async function until(test, why, ms = 120_000) {
  const t0 = Date.now();
  while (!(await test())) {
    must(Date.now() - t0 < ms, why);
    await sleep(1000);
  }
}

// ------------------------------------------------------------ "github.com"

const tls = resolve(out, "..", "tls");
mkdirSync(tls, { recursive: true });
ps(`$ca = New-SelfSignedCertificate -Type Custom -Subject 'CN=lockpick update test' -KeyUsage CertSign, CRLSign -TextExtension '2.5.29.19={critical}{text}ca=1' -CertStoreLocation Cert:\\LocalMachine\\My
$leaf = New-SelfSignedCertificate -DnsName github.com -Signer $ca -CertStoreLocation Cert:\\LocalMachine\\My
Export-Certificate -Cert $ca -FilePath '${join(tls, "ca.cer")}' | Out-Null
Import-Certificate -FilePath '${join(tls, "ca.cer")}' -CertStoreLocation Cert:\\LocalMachine\\Root | Out-Null
Export-PfxCertificate -Cert $leaf -FilePath '${join(tls, "leaf.pfx")}' -Password (ConvertTo-SecureString 'throwaway' -AsPlainText -Force) -CryptoAlgorithmOption AES256_SHA256 | Out-Null
Add-Content -Path "$env:SystemRoot\\System32\\drivers\\etc\\hosts" -Value "\`r\`n127.0.0.1 github.com"
Clear-DnsClientCache`);

let tamper = true;
const asked = [];
const server = createServer({ pfx: readFileSync(join(tls, "leaf.pfx")), passphrase: "throwaway" }, (req, res) => {
  asked.push(req.url);
  console.log(`server: ${req.method} ${req.url}`);
  const base = "/lockpickhq/lockpick-releases/releases";
  if (req.url === `${base}/latest/download/latest.json`) return res.end(readFileSync(join(dist, "latest.json")));
  if (req.url === `${base}/download/v0.5.0/${SETUP}`) {
    const bytes = readFileSync(join(dist, SETUP));
    if (tamper) bytes[bytes.length - 1] ^= 1;
    res.setHeader("content-length", bytes.length);
    return res.end(bytes);
  }
  res.statusCode = 404;
  res.end();
});
await new Promise((ok) => server.listen(443, "127.0.0.1", ok));

// ------------------------------------------------------------ the app

ps(`$k = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments'; New-Item -Path $k -Force | Out-Null; New-ItemProperty -Path $k -Name 'lockpick-desktop.exe' -Value '--remote-debugging-port=${PORT}' -Force | Out-Null`);

async function launch() {
  spawn(exe, [], { env: { ...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` }, stdio: "ignore", detached: true }).unref();
  let app;
  let last = "";
  await until(async () => {
    try {
      const browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
      const page = browser.contexts()[0]?.pages()[0];
      if (!page) return void (await browser.close());
      await page.waitForSelector(".win, .app, main", { timeout: 60_000 });
      app = { browser, page };
      return true;
    } catch (e) {
      if (e.message.split("\n")[0] !== last) console.log(`launch: ${(last = e.message.split("\n")[0])}`);
      return false;
    }
  }, "no window to drive", 4 * 60_000);
  await sleep(3000);
  for (let i = 0; i < 3 && (await app.page.locator("dialog[open]").count()); i++) {
    await app.page.keyboard.press("Escape");
    await sleep(800);
  }
  return app;
}

/** The normal way out: close the window and wait for the process. */
async function close(app) {
  await app?.browser.close().catch(() => {});
  ps("Get-Process lockpick-desktop -ErrorAction SilentlyContinue | ForEach-Object { [void]$_.CloseMainWindow(); if (-not $_.WaitForExit(20000)) { throw 'the app did not close' } }");
}

const invoke = (page, cmd) =>
  page.evaluate(async (cmd) => {
    const t = window.__TAURI_INTERNALS__;
    const args = cmd === "update_install" ? { onProgress: `__CHANNEL__:${t.transformCallback(() => {})}` } : {};
    try {
      return { ok: await t.invoke(cmd, args) };
    } catch (e) {
      return { error: e?.en ?? String(e) };
    }
  }, cmd);

/** Projects and history: what an update must not touch. */
function snapshot() {
  const found = new Map();
  for (const e of readdirSync(data, { withFileTypes: true, recursive: true })) {
    if (!e.isFile() || e.name === "settings.json") continue;
    const path = join(e.parentPath, e.name);
    found.set(path, createHash("sha256").update(readFileSync(path)).digest("hex"));
  }
  return found;
}

/** In the window: the notice in the sidebar, then the button in Settings. */
async function byButton(page) {
  await page.getByText(/0\.5\.0 (está disponível|is available)/).first().waitFor({ timeout: 90_000 });
  await page.screenshot({ path: join(out, "01-notice.png") });
  await page.locator("aside button, nav button").filter({ hasText: /Configurações|Settings/ }).first().click();
  const button = page.locator("button[data-update]");
  await button.scrollIntoViewIfNeeded();
  await page.screenshot({ path: join(out, "02-settings.png") });
  await button.click();
}

let app;
let before = new Map();
await row("instala a versão antiga, varre o exemplo e liga a atualização", async () => {
  execFileSync(oldSetup, ["/S"]);
  await until(() => existsSync(exe), "não instalou");
  // The first start right after an install sometimes never opens its debug port: start again.
  app = await launch().catch(async () => {
    ps("Get-Process lockpick-desktop -ErrorAction SilentlyContinue | Stop-Process -Force; exit 0");
    return launch();
  });
  await app.page.locator("button.ex").first().click();
  await until(() => existsSync(join(data, "projects.json")), "projects.json não foi gravado");
  await sleep(8000);
  await close(app);
  const file = join(data, "settings.json");
  const settings = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
  writeFileSync(file, JSON.stringify({ ...settings, net: { ...settings.net, updates: true } }));
  before = snapshot();
  return version();
});

await row("pacote adulterado é recusado e nada muda", async () => {
  const old = version();
  app = await launch();
  let said;
  if (drive === "button") {
    await byButton(app.page);
    const line = app.page.locator('p.hint[role="status"]').filter({ hasText: /assinatura|signature/i });
    await line.waitFor({ timeout: 90_000 });
    said = await line.innerText();
  } else {
    const found = await invoke(app.page, "update_check");
    must(found.ok?.version === "0.5.0", `não achou: ${JSON.stringify(found)}`);
    said = (await invoke(app.page, "update_install")).error ?? "";
    must(/signature/i.test(said), `resposta: ${said || "instalou"}`);
  }
  await app.page.screenshot({ path: join(out, "03-refused.png") });
  await close(app);
  must(asked.some((u) => u.endsWith(SETUP)), "o pacote nem foi baixado");
  must(version() === old, `versão mudou para ${version()}`);
  return said;
});

await row(`atualiza pelo ${drive === "button" ? "botão da janela" : "comando do app (sem botão na 0.3.1)"} e reabre`, async () => {
  tamper = false;
  app = await launch();
  // What the app said if it did not install: the call only answers on failure.
  let said = "";
  if (drive === "button") await byButton(app.page);
  else {
    must((await invoke(app.page, "update_check")).ok?.version === "0.5.0", "não achou a 0.5.0");
    invoke(app.page, "update_install").then((r) => (said = r.error ?? ""), () => {});
  }
  for (const t0 = Date.now(); version() !== "0.5.0"; await sleep(2000)) {
    if (drive === "button") {
      const lines = await app.page.locator('[role="status"]').allInnerTexts().catch(() => []);
      if (lines.length) console.log(`janela: ${lines.join(" | ")}`);
    }
    if (said || Date.now() - t0 > 5 * 60_000) {
      await app.page.screenshot({ path: join(out, "03b-not-installed.png") }).catch(() => {});
      console.log(ps("Get-Process lockpick-desktop -ErrorAction SilentlyContinue | ForEach-Object { \"| responding=$($_.Responding) threads=$($_.Threads.Count) $(($_.Threads | Group-Object WaitReason | ForEach-Object { $_.Name + ':' + $_.Count }) -join ' ')\" }"));
      console.log(ps("Get-ChildItem $env:TEMP -Recurse -Depth 2 -Filter '*.exe' -ErrorAction SilentlyContinue | ForEach-Object { \"| temp $($_.FullName) $($_.Length)\" }"));
      console.log(ps("Get-CimInstance Win32_Process | Where-Object Name -match 'lockpick|setup' | ForEach-Object { \"$($_.ProcessId) $($_.CommandLine)\" }"));
      throw new Error(`a versão registrada não virou 0.5.0 ${said}`);
    }
  }
  await until(() => ps("@(Get-Process lockpick-desktop -ErrorAction SilentlyContinue).Count") !== "0", "o app não reabriu sozinho");
  await app.browser.close().catch(() => {});
  await sleep(10_000);
  await close();
  return version();
});

await row("a versão nova abre e os dados continuam iguais byte a byte", async () => {
  must(before.size > 0, "não havia dados antes");
  const now = snapshot();
  const lost = [...before].filter(([path, hash]) => now.get(path) !== hash).map(([path]) => path);
  must(!lost.length, `mudaram ou sumiram: ${lost.join(", ")}`);
  app = await launch();
  await app.page.locator(".recent").waitFor({ timeout: 30_000 });
  await app.page.screenshot({ path: join(out, "04-new.png") });
  const info = await invoke(app.page, "app_info");
  await close(app);
  must(info.ok?.version === "0.5.0", `o app diz ${JSON.stringify(info)}`);
  return `${before.size} arquivos`;
});

server.close();
const table = [`### Atualização pelo app (${drive})`, "| Linha | Resultado | Detalhe |", "|---|---|---|", ...rows.map((r) => `| ${r.name} | ${r.ok ? "passou" : "FALHOU"} | ${r.note.replaceAll("|", "/")} |`)].join("\n");
writeFileSync(join(out, "resultado.md"), table + "\n");
if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, table + "\n");
console.log(table);
process.exit(rows.every((r) => r.ok) ? 0 : 1);
