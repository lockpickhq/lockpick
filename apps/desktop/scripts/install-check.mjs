// SPDX-License-Identifier: AGPL-3.0-only
// Install, update, use and uninstall the built app on a clean Windows runner
// (docs/desktop-install.md). Drives the real window through WebView2's debug
// port; native dialogs are answered with SendKeys. Every row is run even when an
// earlier one fails, and the table says which passed. Changes the machine it
// runs on: it is meant for CI, never for someone's computer.
//
//   node scripts/install-check.mjs <old-setup.exe> <new-setup.exe> <new.msi> <out-dir>
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

if (process.env.CI !== "true") throw new Error("install-check changes the machine: it only runs in CI");
const [oldSetup, newSetup, msi, out] = process.argv.slice(2).map((p) => resolve(p));
mkdirSync(out, { recursive: true });

const env = process.env;
const program = join(env.LOCALAPPDATA, "Lockpick");
const exe = join(program, "lockpick-desktop.exe");
const data = join(env.APPDATA, "com.getlockpick.desktop");
const PORT = 9222;
const rows = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const ps = (script) => execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8" }).trim();
const quote = (s) => `'${s.replaceAll("'", "''")}'`;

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

const must = (ok, why) => {
  if (!ok) throw new Error(why);
};

async function until(test, why, ms = 60_000) {
  const t0 = Date.now();
  while (!test()) {
    must(Date.now() - t0 < ms, why);
    await sleep(500);
  }
}

/** Every file under `dir` with a hash of its bytes. */
function snapshot(dir) {
  const found = new Map();
  if (!existsSync(dir)) return found;
  for (const e of readdirSync(dir, { withFileTypes: true, recursive: true })) {
    if (!e.isFile()) continue;
    const path = join(e.parentPath, e.name);
    found.set(path, createHash("sha256").update(readFileSync(path)).digest("hex"));
  }
  return found;
}

async function launch() {
  const child = spawn(exe, [], {
    env: { ...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
    stdio: "ignore",
    detached: true,
  });
  child.unref();
  const t0 = Date.now();
  for (;;) {
    try {
      const browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
      const page = browser.contexts()[0]?.pages()[0];
      if (page) {
        await page.waitForSelector(".win, .app, main", { timeout: 60_000 });
        await sleep(2000);
        return { browser, page, pid: child.pid };
      }
      await browser.close();
    } catch (e) {
      if (Date.now() - t0 >= 90_000) {
        console.log(ps("Get-CimInstance Win32_Process | Where-Object Name -match 'lockpick|msedgewebview2' | ForEach-Object { \"$($_.ProcessId) $($_.CommandLine)\" }"));
        throw new Error(`no window to drive: ${e.message.split("\n")[0]}`);
      }
    }
    await sleep(1000);
  }
}

/** The normal way out: close the window and wait for the process. */
async function close(app) {
  await app.browser.close().catch(() => {});
  ps(`$p = Get-Process -Id ${app.pid} -ErrorAction SilentlyContinue; if ($p) { [void]$p.CloseMainWindow(); if (-not $p.WaitForExit(20000)) { throw 'the app did not close' } }`);
}

const shot = (page, name) => page.screenshot({ path: join(out, `${name}.png`) });

/** Closes the dialogs a start may open (first run, What's new), saying which. */
async function dismiss(page, name) {
  const seen = [];
  for (let i = 0; i < 3; i++) {
    const open = page.locator("dialog[open]").first();
    if (!(await open.count())) break;
    seen.push((await open.getAttribute("class")) ?? "dialog");
    await shot(page, `${name}-dialog-${i}`);
    await page.keyboard.press("Escape");
    await sleep(800);
  }
  return seen.join(", ");
}

/** Types a path into the system dialog the app just opened. */
function answerDialog(path, name) {
  const script = fileURLToPath(new URL("./install-check-dialog.ps1", import.meta.url));
  execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", script, "-Path", path, "-Shot", join(out, `${name}-dialog.png`)], { stdio: "inherit", timeout: 90_000 });
}

const sidebar = (page, label) => page.locator("aside button, nav button").filter({ hasText: label }).first();

// The runner is elevated, where WebView2 ignores the environment variable: the
// debug port is also asked for through its machine policy.
ps(`$k = 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments'; New-Item -Path $k -Force | Out-Null; New-ItemProperty -Path $k -Name 'lockpick-desktop.exe' -Value '--remote-debugging-port=${PORT}' -Force | Out-Null`);

// ------------------------------------------------------------ old version

let before = new Map();
await row("0.3.1: instala sem perguntas (/S)", async () => {
  execFileSync(oldSetup, ["/S"]);
  await until(() => existsSync(exe), "lockpick-desktop.exe não apareceu");
});

await row("0.3.1: abre e varre o app de exemplo", async () => {
  const app = await launch();
  try {
    await dismiss(app.page, "old");
    await app.page.locator("button.ex").first().click();
    await until(() => existsSync(join(data, "projects.json")), "projects.json não foi gravado");
    await sleep(8000);
    await dismiss(app.page, "old-scan");
    await shot(app.page, "01-old-after-scan");
  } finally {
    await close(app);
  }
  before = snapshot(data);
  return `${before.size} arquivos de dados`;
});

// ------------------------------------------------------------ update

await row("atualiza por cima no modo do atualizador (/P /UPDATE)", async () => {
  execFileSync(newSetup, ["/P", "/UPDATE"], { timeout: 5 * 60_000 });
  await sleep(3000);
  const version = ps("(Get-ItemProperty HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* | Where-Object DisplayName -eq Lockpick).DisplayVersion");
  must(version === "0.5.0", `versão registrada: ${version || "nenhuma"}`);
  return version;
});

await row("atualização mantém os dados (arquivos iguais byte a byte)", () => {
  must(before.size > 0, "não havia dados antes");
  const now = snapshot(data);
  const lost = [...before].filter(([path, hash]) => now.get(path) !== hash).map(([path]) => path);
  must(!lost.length, `mudaram ou sumiram: ${lost.join(", ")}`);
});

await row("versão nova abre e mostra o projeto de antes", async () => {
  const app = await launch();
  try {
    await shot(app.page, "02-new-first-open");
    const dialogs = await dismiss(app.page, "new");
    await app.page.locator(".recent").waitFor({ timeout: 30_000 });
    await shot(app.page, "03-new-home");
    return `diálogos ao abrir: ${dialogs || "nenhum"}`;
  } finally {
    await close(app);
  }
});

// ------------------------------------------------------------ use it end to end

const work = join(env.RUNNER_TEMP ?? env.TEMP, "lockpick-e2e");
mkdirSync(work, { recursive: true });
const folder = join(work, "loja");
const report = join(work, "laudo.html");
let app = null;

await row("uso: escolhe uma pasta no diálogo do Windows e varre", async () => {
  // The same vulnerable app the desktop embeds as its example, as a folder of the user's.
  cpSync(resolve("../../examples/next-supabase-vulnerable"), folder, { recursive: true });
  app = await launch();
  await dismiss(app.page, "use");
  await app.page.keyboard.press("Control+o");
  answerDialog(folder, "folder");
  await app.page.locator(".overview").waitFor({ timeout: 90_000 });
  await sleep(1500);
  await dismiss(app.page, "scan");
  await shot(app.page, "04-overview");
  return (await app.page.locator(".overview").innerText()).match(/\d+ de 100|\d+ of 100/)?.[0] ?? "";
});

if (app && !(await app.page.locator(".overview").count())) {
  await close(app).catch(() => ps(`Stop-Process -Id ${app.pid} -Force -ErrorAction SilentlyContinue`));
  app = await launch();
  await dismiss(app.page, "fallback");
  await app.page.locator("aside, nav").getByText(/Projetos|Projects/).first().click();
  await app.page.locator(".recent .open").first().click();
  await app.page.locator(".overview").waitFor({ timeout: 60_000 });
}

await row("uso: lê o caminho do invasor e um achado", async () => {
  await sidebar(app.page, /Caminhos|paths/i).click();
  await app.page.locator(".route .stop.fail").first().waitFor();
  await shot(app.page, "05-paths");
  await sidebar(app.page, /Achados|Findings/i).click();
  await app.page.locator(".groups .row").first().click();
  await sleep(1000);
  await shot(app.page, "06-finding");
});

// The same story the site tells, from the real app: the anon key, the request,
// the table with no rule, the orders read. Before "Fix all" closes the path.
await row("capturas do site: caminho da tabela de pedidos", async () => {
  const page = app.page;
  const cdp = await page.context().newCDPSession(page);
  const size = (width, height, deviceScaleFactor) => cdp.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor, mobile: false });
  const setting = async (name) => {
    await sidebar(page, /Configurações|Settings/i).click();
    await page.getByRole("radio", { name, exact: true }).click();
  };
  const made = [];
  try {
    for (const [lang, language, themes] of [["pt", "Português (Brasil)", { dark: "Escuro", light: "Claro" }], ["en", "English", { dark: "Dark", light: "Light" }]]) {
      await setting(language);
      for (const [theme, label] of Object.entries(themes)) {
        await setting(label);
        await sidebar(page, /Caminhos|Attack paths/i).click();
        for (const [w, h, scale] of [[1920, 1080, 1], [1200, 800, 2]]) {
          await size(w, h, scale);
          const tabs = page.locator(".paths .tabs button");
          let found = false;
          for (let i = 0; i < (await tabs.count()) && !found; i++) {
            await tabs.nth(i).click();
            found = (await page.locator(".paths .why").innerText()).includes("/rest/v1/orders");
          }
          must(found, "o caminho da tabela de pedidos não apareceu");
          await page.mouse.move(0, 0);
          await page.evaluate(() => document.activeElement?.blur());
          await sleep(800);
          await shot(page, `site-caminho-pedidos-${lang}-${theme}-${w}`);
          made.push(`${lang}-${theme}-${w}`);
        }
      }
    }
  } finally {
    await cdp.send("Emulation.clearDeviceMetricsOverride");
    await setting("Português (Brasil)");
    await setting("Escuro");
  }
  return `${made.length} capturas`;
});

await row("uso: corrige tudo o que dá", async () => {
  await sidebar(app.page, /Corrigir tudo|Fix all/i).click();
  await app.page.locator(".fa .files li").first().waitFor();
  await sleep(2000);
  await shot(app.page, "07-fix-review");
  await app.page.locator(".fa .bar [data-apply]:not(:disabled)").click();
  // A local fix goes to the overview with the new score (a pull request stays here).
  await app.page.locator(".overview").waitFor({ timeout: 90_000 });
  await sleep(1500);
  await shot(app.page, "08-fix-done");
});

await row("uso: confere de novo e a nota sobe", async () => {
  await sidebar(app.page, /Painel|Overview/i).click();
  await app.page.getByRole("button", { name: /Varrer de novo|Scan again/i }).first().click();
  await sleep(1000);
  await app.page.locator(".overview").waitFor({ timeout: 90_000 });
  await sleep(2000);
  await shot(app.page, "09-rescanned");
  return (await app.page.locator(".overview").innerText()).match(/\d+ de 100|\d+ of 100/)?.[0] ?? "";
});

await row("uso: exporta o laudo em HTML", async () => {
  await sidebar(app.page, /Achados|Findings/i).click();
  // Narrow window: an open finding slides over the list and its buttons.
  await app.page.keyboard.press("Escape");
  await sleep(800);
  await app.page.locator(".export > button").click();
  await app.page.locator(".export [role=menuitem]").first().click();
  answerDialog(report, "save");
  await until(() => existsSync(report) && statSync(report).size > 1000, "o arquivo não foi gravado");
  await shot(app.page, "10-exported");
  must(readFileSync(report, "utf8").includes("M1 1H8.8V15.2L1 23Z"), "laudo sem a logo nova");
  return `${Math.round(statSync(report).size / 1024)} KB`;
});

if (app) await close(app).catch((e) => console.log(e.message));

// ------------------------------------------------------------ uninstall


await row("desinstala (/S): o programa sai e os dados ficam", async () => {
  execFileSync(join(program, "uninstall.exe"), ["/S"]);
  await until(() => !existsSync(exe), "o programa continuou instalado");
  must(existsSync(join(data, "projects.json")), "os dados foram apagados");
});

// ------------------------------------------------------------ standard user and MSI

const user = "lptester";
const password = `Lp-${createHash("sha256").update(String(Math.random())).digest("hex").slice(0, 10)}!`;
const shared = join(env.PUBLIC, "lockpick-setup.exe");
const asUser = (file, args) =>
  ps(`$c = New-Object System.Management.Automation.PSCredential(${quote(user)}, (ConvertTo-SecureString ${quote(password)} -AsPlainText -Force)); $p = Start-Process -FilePath ${quote(file)} -ArgumentList ${quote(args)} -Credential $c -LoadUserProfile -WorkingDirectory $env:PUBLIC -PassThru -Wait; $p.ExitCode`);

await row("usuário comum (sem admin): instala e desinstala", async () => {
  cpSync(newSetup, shared);
  ps(`net user ${user} ${quote(password)} /add | Out-Null`);
  must(!ps("(Get-LocalGroupMember -Group Administrators).Name").includes(user), "o usuário de teste virou admin");
  asUser(shared, "/S");
  const home = join(env.SystemDrive, "\\Users", user, "AppData", "Local", "Lockpick");
  await until(() => existsSync(join(home, "lockpick-desktop.exe")), "não instalou na pasta do usuário");
  asUser(join(home, "uninstall.exe"), "/S");
  await until(() => !existsSync(join(home, "lockpick-desktop.exe")), "não desinstalou");
  return "não abri a janela com esse usuário";
});

const perMachine = join(env.ProgramFiles, "Lockpick", "lockpick-desktop.exe");
const msiexec = (verb, log) => execFileSync("msiexec.exe", [verb, msi, "/qn", "/norestart", "/l*v", join(out, log)], { timeout: 5 * 60_000 });

// The setup.exe leaves its folder in the registry, and the MSI reads it back.
await row("MSI depois do setup.exe já ter passado pela máquina: onde instala", async () => {
  msiexec("/i", "msi-after-exe.log");
  const found = [perMachine, exe].filter(existsSync);
  msiexec("/x", "msi-after-exe-remove.log");
  must(found.length > 0, "não instalou");
  return found.join(", ");
});

await row("MSI em português numa máquina sem o setup.exe: instala por máquina e desinstala", async () => {
  ps("Get-ChildItem HKCU:\\Software -ErrorAction SilentlyContinue | ForEach-Object { $k = Join-Path $_.PSPath 'Lockpick'; if (Test-Path $k) { Remove-Item $k -Recurse -Force } }");
  msiexec("/i", "msi.log");
  must(existsSync(perMachine), "não instalou em Program Files");
  msiexec("/x", "msi-remove.log");
  must(!existsSync(perMachine), "não desinstalou");
});

const table = ["| Linha | Resultado | Detalhe |", "|---|---|---|", ...rows.map((r) => `| ${r.name} | ${r.ok ? "passou" : "FALHOU"} | ${r.note.replaceAll("|", "/")} |`)].join("\n");
writeFileSync(join(out, "resultado.md"), table + "\n");
if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, table + "\n");
console.log(table);
process.exit(rows.every((r) => r.ok) ? 0 : 1);
