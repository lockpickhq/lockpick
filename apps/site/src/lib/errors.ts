// The CLI's error codes (LP-E0xx), read from crates/cli/src/errors.rs at build
// time: the message and the hint the CLI prints, in both languages. The CLI
// links every error to https://getlockpick.com/docs/errors#lp-e0xx, so the
// errors page has one anchor per code and test-static checks that none is
// missing.
import fs from "node:fs";
import path from "node:path";

export interface CliErrorDoc { code: string; id: string; message: { en: string; pt: string }; hint?: { en: string; pt: string } }

const src = fs.readFileSync(path.resolve(process.cwd(), "../../crates/cli/src/errors.rs"), "utf8");
const SCHEMA_URL = /pub const SCHEMA_URL: &str = "([^"]+)"/.exec(
  fs.readFileSync(path.resolve(process.cwd(), "../../crates/cli/src/config.rs"), "utf8"),
)?.[1];

// String literals in order, unescaped; format! placeholders become "…" (the
// path, the rule id...), except the schema URL (`url`), which is known.
const literals = (s: string, url = false) =>
  [...s.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) =>
    m[1]
      .replace(/\\"/g, '"')
      .replace(/\\\\/g, "\\")
      .replace(/\{\}/g, url && SCHEMA_URL ? SCHEMA_URL : "…")
      .replace(/\{[\w:?]+\}/g, "…")
      .replace(/…\./g, "…"),
  );

// Text between the opening of `L::new(` and its matching `)`.
function callArgs(s: string, from: number): string {
  let depth = 0;
  for (let i = from; i < s.length; i++) {
    if (s[i] === '"') { i++; while (i < s.length && s[i] !== '"') i += s[i] === "\\" ? 2 : 1; continue; }
    if (s[i] === "(") depth++;
    if (s[i] === ")" && --depth === 0) return s.slice(from, i + 1);
  }
  return "";
}
// The two arguments of `L::new(en, pt)`: a literal, or `format!("...", args)`
// whose first literal is the text. Walks the call once, tracking depth.
const pair = (args: string) => {
  const out: string[] = [];
  let depth = 0;
  let formatDepth = -1; // depth of the format!( call whose literal we still need
  for (let i = 0; i < args.length; i++) {
    const c = args[i];
    if (c === '"') {
      const start = i;
      i++;
      while (i < args.length && args[i] !== '"') i += args[i] === "\\" ? 2 : 1;
      const lit = args.slice(start, i + 1);
      if (depth === 1 || depth === formatDepth) { out.push(literals(lit, args.includes("SCHEMA_URL"))[0]); formatDepth = -1; }
      continue;
    }
    if (c === "(") { depth++; if (args.slice(Math.max(0, i - 7), i) === "format!") formatDepth = depth; }
    if (c === ")") depth--;
  }
  return out.length >= 2 ? { en: out[0], pt: out[1] } : undefined;
};

// Only the constructors (`Self::new("LP-E0xx", ...)`), not the test catalog.
const codes = [...src.matchAll(/Self::new\(\s*"(LP-E\d{3})",/g)];
export const cliErrors: CliErrorDoc[] = codes.map((m, k) => {
  const end = k + 1 < codes.length ? codes[k + 1].index! : src.length;
  const block = src.slice(m.index!, end);
  const msgAt = block.indexOf("L::new(");
  const hintAt = block.indexOf(".hint(");
  const hintNew = hintAt >= 0 ? block.indexOf("L::new(", hintAt) : -1;
  const message = pair(callArgs(block, msgAt + "L::new".length));
  if (!message) throw new Error(`errors.ts: could not read the message of ${m[1]} in crates/cli/src/errors.rs`);
  const hint = hintNew >= 0 ? pair(callArgs(block, hintNew + "L::new".length)) : undefined;
  return { code: m[1], id: m[1].toLowerCase(), message, hint };
});
