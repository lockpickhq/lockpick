// Records the real terminal output of the Lockpick CLI on the repository's example apps.
// The site renders these files verbatim (ANSI colors -> HTML at build time); nothing is hand-written.
//
//   LOCKPICK_BIN=../../target/release/lockpick LOCKPICK_ROOT=../.. npm run capture-cli
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(process.env.LOCKPICK_ROOT ?? path.join(here, "../../.."));
const bin = process.env.LOCKPICK_BIN ?? path.join(root, "target/release/lockpick");
const out = path.join(here, "../src/data/cli");
fs.mkdirSync(out, { recursive: true });

const runs = {
  "scan-vulnerable": ["scan", "examples/next-supabase-vulnerable"],
  "fix-vulnerable": ["fix", "examples/next-supabase-vulnerable", "--dry-run"],
  "scan-safe": ["scan", "examples/next-supabase-safe"],
  "scan-firebase": ["scan", "examples/vite-firebase-vulnerable"],
};

// A fresh score history, so the captures do not depend on earlier scans on this
// machine ("since the last scan" deltas): the first language has none, the
// second compares with the first, with nothing moved.
const state = fs.mkdtempSync(path.join(os.tmpdir(), "lockpick-capture-"));
process.on("exit", () => fs.rmSync(state, { recursive: true, force: true }));
const run = (args) => {
  try {
    return execFileSync(bin, args, {
      cwd: root,
      env: { ...process.env, CLICOLOR_FORCE: "1", LOCKPICK_STATE_DIR: state },
      encoding: "utf8",
    });
  } catch (e) {
    if (typeof e.stdout === "string" && e.stdout) return e.stdout; // exit 1 = findings, still a valid report
    throw e;
  }
};

const version = run(["--version"]).trim();
for (const lang of ["en", "pt"]) {
  for (const [name, args] of Object.entries(runs)) {
    fs.writeFileSync(path.join(out, `${name}.${lang}.ansi`), run([...args, "--lang", lang]));
  }
}
for (const lang of ["en", "pt"]) fs.writeFileSync(path.join(out, `rules.${lang}.json`), run(["rules", "--json", "--lang", lang]));

// The report of the same example (the landing's report section and the PDF it
// links to): lockpick report on the scan's JSON. A build without the PDF engine
// writes HTML instead, and CHROME (a Chrome or Edge executable) prints it.
const today = new Date().toISOString().slice(0, 10);
const reportDir = path.join(here, "../src/data/report");
const pdfDir = path.join(here, "../public/landing");
fs.mkdirSync(reportDir, { recursive: true });
for (const lang of ["en", "pt"]) {
  const json = path.join(state, `scan.${lang}.json`);
  fs.writeFileSync(json, run(["scan", "examples/next-supabase-vulnerable", "--json", "--lang", lang]));
  const report = (format, file) => run(["report", json, "--format", format, "--date", today, "-o", file]);
  report("md", path.join(reportDir, `example.${lang}.md`));
  const pdf = path.join(pdfDir, `laudo-exemplo.${lang}.pdf`);
  try {
    report("pdf", pdf);
  } catch {
    if (!process.env.CHROME) throw new Error("this lockpick has no PDF engine: set CHROME to print the HTML report");
    const html = path.join(state, `report.${lang}.html`);
    report("html", html);
    const { chromium } = await import("playwright-core");
    const browser = await chromium.launch({ executablePath: process.env.CHROME });
    const page = await browser.newPage();
    await page.goto(`file://${html.replace(/\\/g, "/")}`);
    await page.pdf({ path: pdf, format: "A4", printBackground: true, tagged: true, outline: true });
    await browser.close();
  }
}

// `--help` of every command (and of the commands with subcommands, like db and
// hook) for the command reference in the docs. clap prints help in English.
const commandsOf = (help) =>
  [...(help.split(/\nCommands:\n/)[1] ?? "").split(/\n\n/)[0].matchAll(/^ {2}([a-z][\w-]*)\s+(.+)$/gm)]
    .map((m) => ({ name: m[1], about: m[2].trim() }))
    .filter((c) => c.name !== "help");
// No colors (CLICOLOR_FORCE is on for the captures above), no ".exe", LF only.
const clean = (s) => s.replace(/\x1b\[[0-9;]*m/g, "").replace(/lockpick\.exe/g, "lockpick").replace(/\r\n/g, "\n").trimEnd();
const top = clean(run(["--help"]));
const help = { top, commands: [] };
for (const c of commandsOf(top)) {
  const text = clean(run([c.name, "--help"]));
  const subs = commandsOf(text).map((s) => ({ ...s, help: clean(run([c.name, s.name, "--help"])) }));
  help.commands.push({ ...c, help: text, subs });
}
fs.writeFileSync(path.join(out, "help.json"), JSON.stringify(help, null, 2) + "\n");
fs.writeFileSync(
  path.join(out, "meta.json"),
  JSON.stringify({ version, capturedAt: new Date().toISOString().slice(0, 10), commands: runs }, null, 2) + "\n",
);
console.log(`captured ${version} -> ${path.relative(process.cwd(), out)}`);
