// Copies the rule metadata (title, explanation, fix, severity, category, autofix) from
// crates/engine/rules/*.yaml into src/data/rules.json, so the site lists exactly what the engine checks.
//
//   npm run capture-rules
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import YAML from "yaml";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(process.env.LOCKPICK_ROOT ?? path.join(here, "../../.."));
const dir = path.join(root, "crates/engine/rules");
const clean = (s) => (s ?? "").replace(/\s+/g, " ").trim();
// The site groups rules by technology (src/i18n.ts categoryOrder). Rule format 2 uses
// `category` for the score area (data, auth...), so the group comes from the id's area.
const groupOf = { SUPA: "supabase", FB: "firebase", API: "nextjs", SEC: "secrets", STRIPE: "payments", CFG: "config", DEP: "dependencies" };
const rules = fs
  .readdirSync(dir)
  .filter((f) => f.endsWith(".yaml"))
  .sort()
  .map((f) => {
    const r = YAML.parse(fs.readFileSync(path.join(dir, f), "utf8"));
    const both = (o) => ({ en: clean(o?.en), pt: clean(o?.pt) });
    return { id: r.id, severity: r.severity, category: groupOf[r.id.split("-")[1]] ?? r.category, autofix: r.autofix ?? null, title: both(r.title), explain: both(r.explain.dev), fix: both(r.fix), references: r.references ?? [] };
  });
const unknown = rules.filter((r) => !Object.values(groupOf).includes(r.category));
if (unknown.length) throw new Error(`no site group for ${unknown.map((r) => r.id).join(", ")}`);
fs.writeFileSync(path.join(here, "../src/data/rules.json"), JSON.stringify(rules, null, 2) + "\n");
console.log(`${rules.length} rules -> src/data/rules.json`);
