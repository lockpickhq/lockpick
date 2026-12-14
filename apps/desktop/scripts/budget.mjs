// SPDX-License-Identifier: AGPL-3.0-only
// The desktop budget (X8): measures the app and fails above the limits in
// scripts/budgets.mjs.
//
//   node scripts/budget.mjs front [dist]          the page: JS and CSS (gzip), fonts
//   node scripts/budget.mjs bundle <os> <dir>...  the executable and the installers
//   node scripts/budget.mjs run <exe>             Windows: time to the window, memory at rest
//
// Prints a table (also to the job summary in GitHub Actions) and exits 1
// when a number is over its limit, or a budgeted file is missing.
import { appendFileSync, existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { execFileSync } from "node:child_process";
import { gzipSync } from "node:zlib";
import { budgets } from "./budgets.mjs";

/** Every file under `dir`, recursively (or `dir` itself, if a file). */
export function walk(dir) {
  if (!existsSync(dir)) throw new Error(`${dir} does not exist (an artifact missing?)`);
  if (statSync(dir).isFile()) return [dir];
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)],
  );
}

/** Font subsets the app has no use for: its text is Portuguese and English. */
const STRAY_FONT = /(cyrillic|greek|vietnamese|hebrew|arabic|devanagari)/i;

/** The built page: JS and CSS gzipped (what the user's disk and memory see
 * is larger, but gzip tracks real growth and is the usual unit), fonts as
 * they are (already compressed). */
export function measureFront(dir) {
  const m = { js_gzip: 0, css_gzip: 0, fonts: 0 };
  const stray = [];
  for (const f of walk(dir)) {
    if (f.endsWith(".js")) m.js_gzip += gzipSync(readFileSync(f), { level: 9 }).length;
    else if (f.endsWith(".css")) m.css_gzip += gzipSync(readFileSync(f), { level: 9 }).length;
    else if (/\.(woff2?|ttf|otf)$/.test(f)) {
      m.fonts += statSync(f).size;
      if (STRAY_FONT.test(basename(f))) stray.push(basename(f));
    }
  }
  return { measured: m, errors: stray.map((f) => `unused font subset in the build: ${f}`) };
}

/** What a file of `tauri build` is, by its path; null for the rest. */
export function classify(path) {
  const p = path.replaceAll("\\", "/");
  const name = p.slice(p.lastIndexOf("/") + 1);
  // The executable itself, not its copies inside the bundles (the AppImage's
  // AppDir, the macOS .app).
  if ((name === "lockpick-desktop" || name === "lockpick-desktop.exe") && !p.includes("/bundle/")) return "exe";
  // One MSI per language (X9), each measured and budgeted on its own.
  if (name.endsWith(".msi")) {
    const lang = /_([a-z]{2})-([A-Z]{2})\.msi$/.exec(name);
    return lang ? `msi_${lang[1]}_${lang[2].toLowerCase()}` : "msi";
  }
  if (/\/nsis\/[^/]+-setup\.exe$/.test(p)) return "nsis";
  if (name.endsWith(".deb")) return "deb";
  if (name.endsWith(".rpm")) return "rpm";
  if (name.endsWith(".AppImage")) return "appimage";
  if (name.endsWith(".dmg")) return "dmg";
  return null;
}

/** The executable and the installers under `dirs` (folders or files). Two files of one kind
 * (an old build left behind) are an error: the number would be a guess. */
export function measureBundle(...dirs) {
  const measured = {};
  const errors = [];
  for (const f of dirs.flatMap(walk)) {
    const kind = classify(f);
    if (!kind) continue;
    if (kind in measured) errors.push(`more than one ${kind}: ${f}`);
    measured[kind] = statSync(f).size;
  }
  return { measured, errors };
}

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : Math.round((s[s.length / 2 - 1] + s[s.length / 2]) / 2);
};

/** The launches of budget-run.ps1: the first one (a new WebView2 profile),
 * then the median of the others. */
export function summarizeRuns(runs) {
  if (runs.length < 2) throw new Error("need at least two launches: the first, then the warm ones");
  const warm = runs.slice(1);
  return {
    first_window_ms: runs[0].window_ms,
    window_ms: median(warm.map((r) => r.window_ms)),
    private_bytes: median(warm.map((r) => r.private_bytes)),
  };
}

/** Every budgeted number against its limit. A limit with no number (a file
 * that was renamed or not built) fails, and so does a number with no limit:
 * both would let a size go unchecked. */
export function check(measured, limits) {
  const rows = [];
  for (const [metric, limit] of Object.entries(limits)) {
    const value = measured[metric];
    rows.push({ metric, value, limit, ok: value !== undefined && value <= limit });
  }
  for (const [metric, value] of Object.entries(measured)) {
    if (!(metric in limits)) rows.push({ metric, value, limit: undefined, ok: false });
  }
  return rows;
}

const human = (metric, n) => {
  if (n === undefined) return "missing";
  if (metric.endsWith("_ms")) return `${n} ms`;
  if (n >= 1024 * 1024) return `${(n / 1024 / 1024).toFixed(2)} MiB (${n})`;
  return `${(n / 1024).toFixed(1)} KiB (${n})`;
};

/** The table for the log and the job summary, and the errors to print. */
export function report(title, rows, errors = []) {
  const lines = [`### ${title}`, "", "| | measured | budget | |", "|---|---:|---:|---|"];
  const problems = [...errors];
  for (const r of rows) {
    const limit = r.limit === undefined ? "none" : human(r.metric, r.limit);
    lines.push(`| ${r.metric} | ${human(r.metric, r.value)} | ${limit} | ${r.ok ? "ok" : "**over**"} |`);
    if (r.ok) continue;
    if (r.value === undefined) problems.push(`${title}: ${r.metric} was not measured (budget ${limit})`);
    else if (r.limit === undefined) problems.push(`${title}: ${r.metric} has no budget in scripts/budgets.mjs`);
    else problems.push(`${title}: ${r.metric} is ${human(r.metric, r.value)}, over its budget of ${limit}`);
  }
  for (const e of errors) lines.push("", `- ${e}`);
  return { text: lines.join("\n") + "\n", problems };
}

/** Opens the app a few times (scripts/budget-run.ps1) and reads its numbers. */
function launch(exe) {
  const ps1 = fileURLToPath(new URL("./budget-run.ps1", import.meta.url));
  const out = execFileSync(
    "powershell.exe",
    ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", ps1, "-Exe", resolve(exe)],
    { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], timeout: 10 * 60 * 1000 },
  );
  const runs = JSON.parse(out.trim());
  for (const [i, r] of runs.entries()) {
    console.log(
      `launch ${i + 1}: window in ${r.window_ms} ms, ${r.processes} processes, ` +
        `private ${(r.private_bytes / 1024 / 1024).toFixed(1)} MiB, working set ${(r.working_set_bytes / 1024 / 1024).toFixed(1)} MiB`,
    );
  }
  return summarizeRuns(runs);
}

function main([cmd, ...args]) {
  let title;
  let result;
  let limits;
  if (cmd === "front") {
    title = "desktop front";
    result = measureFront(args[0] ?? "dist");
    limits = budgets.front;
  } else if (cmd === "bundle" && args.length >= 2 && Object.hasOwn(budgets, args[0]) && args[0] !== "front") {
    title = `desktop ${args[0]}`;
    result = measureBundle(...args.slice(1));
    // The launch numbers come from `run`.
    limits = Object.fromEntries(Object.entries(budgets[args[0]]).filter(([k]) => !/(_ms|_bytes)$/.test(k)));
  } else if (cmd === "run" && args.length === 1) {
    title = "desktop windows, launch";
    result = { measured: launch(args[0]), errors: [] };
    limits = Object.fromEntries(Object.entries(budgets.windows).filter(([k]) => /(_ms|_bytes)$/.test(k)));
  } else {
    console.error("usage: budget.mjs front [dist] | bundle <windows|linux|macos> <dir>... | run <exe>");
    return 2;
  }
  const { text, problems } = report(title, check(result.measured, limits), result.errors);
  console.log(text);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, text + "\n");
  for (const p of problems) console.log(process.env.GITHUB_ACTIONS ? `::error::${p}` : `error: ${p}`);
  return problems.length ? 1 : 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = main(process.argv.slice(2));
}
