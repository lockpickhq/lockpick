// The chat's logic, with no DOM and no network: what a pasted text is, what
// the answer holds, and the share link. scripts/test-chat.mjs runs it in Node.
// Nothing here may fetch, send or store anything.

export interface Rule {
  id: string; sev: string; sevLabel: string; cat: string; title: string; url: string;
  plain: string; dev: string; attack: string; fix: string; autofix: boolean;
  bad: { file: string; code: string } | null; good: { file: string; code: string } | null;
  words: string;
}

export interface Step { title: string; file?: string; line?: number }
export interface Hit { rule: string; sev: string; title?: string; file?: string; line?: number; path?: Step[] }
export interface Group { rule: string; sev: string; title?: string; hits: Hit[] }
export interface ReportLite { grade: string | null; overall: number | null; total: number; hiddenCritical: number; groups: Group[] }

export type Answer =
  | { kind: "report"; report: ReportLite }
  | { kind: "rules"; ids: string[] }
  | { kind: "search"; ids: string[] }
  | { kind: "error"; message: "badJson" | "notReport" | "tooBig" | "nothing" | "badLink"; detail?: string };

export const SEVERITIES = ["critical", "high", "medium", "low", "info"] as const;
const GRADES = ["A+", "A", "B", "C", "D", "F"];
export const MAX_INPUT = 5 * 1024 * 1024;
const RULE_ID = /^LP-[A-Z0-9]+-\d{3}$/;
const sevRank = (s: string) => {
  const i = (SEVERITIES as readonly string[]).indexOf(s);
  return i < 0 ? SEVERITIES.length : i;
};

const str = (x: unknown, max = 300): string | undefined =>
  typeof x === "string" && x.length > 0 ? x.slice(0, max) : undefined;
const int = (x: unknown): number | undefined =>
  typeof x === "number" && Number.isInteger(x) && x > 0 && x < 1e9 ? x : undefined;
const sev = (x: unknown): string => (typeof x === "string" && (SEVERITIES as readonly string[]).includes(x) ? x : "info");

/** Reads what the chat needs from a `lockpick scan --json` document. */
export function readReport(doc: unknown): ReportLite | null {
  if (!doc || typeof doc !== "object") return null;
  const d = doc as Record<string, unknown>;
  if (d.schema !== "lockpick.report.v1" || !Array.isArray(d.findings)) return null;
  const score = (d.score && typeof d.score === "object" ? d.score : {}) as Record<string, unknown>;
  const hits: Hit[] = [];
  for (const f of d.findings.slice(0, 5000)) {
    if (!f || typeof f !== "object") continue;
    const x = f as Record<string, unknown>;
    const rule = str(x.rule_id, 40);
    if (!rule) continue;
    const path = Array.isArray(x.path)
      ? x.path.slice(0, 12).flatMap((s): Step[] => {
          const st = (s && typeof s === "object" ? s : {}) as Record<string, unknown>;
          const title = str(st.title);
          return title ? [{ title, file: str(st.file), line: int(st.line) }] : [];
        })
      : [];
    hits.push({ rule, sev: sev(x.severity), title: str(x.title), file: str(x.file), line: int(x.line), path: path.length ? path : undefined });
  }
  const hidden = Array.isArray(d.hidden) ? d.hidden : [];
  const hiddenCritical = hidden.reduce((n: number, h) => {
    const x = (h && typeof h === "object" ? h : {}) as Record<string, unknown>;
    return n + (x.kind === "exception" ? int(x.critical) ?? 0 : 0);
  }, 0);
  return {
    grade: typeof score.grade === "string" && GRADES.includes(score.grade) ? score.grade : null,
    overall: typeof score.overall === "number" && score.overall >= 0 && score.overall <= 100 ? Math.round(score.overall) : null,
    total: hits.length,
    hiddenCritical,
    groups: group(hits),
  };
}

/** Findings by rule, worst severity first, then the most hits. */
export function group(hits: Hit[]): Group[] {
  const by = new Map<string, Group>();
  for (const h of hits) {
    const g = by.get(h.rule);
    if (!g) by.set(h.rule, { rule: h.rule, sev: h.sev, title: h.title, hits: [h] });
    else {
      g.hits.push(h);
      if (sevRank(h.sev) < sevRank(g.sev)) g.sev = h.sev;
    }
  }
  return [...by.values()].sort((a, b) => sevRank(a.sev) - sevRank(b.sev) || b.hits.length - a.hits.length || a.rule.localeCompare(b.rule));
}

const fold = (s: string) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
const STOP = new Set("a an and are as at be by do does for from how i in is it my no not of on or the this to what when why with o os as um uma de do da dos das e em no na nos nas que por para com sem meu minha se ao".split(" "));

/** Rules whose words match the most terms of a question. */
export function search(rules: Rule[], text: string, max = 3): string[] {
  const terms = fold(text).split(/[^a-z0-9_+-]+/).filter((w) => w.length > 1 && !STOP.has(w));
  if (terms.length === 0) return [];
  const scored = rules.map((r) => {
    const title = fold(r.title);
    const words = fold(r.words);
    let score = 0;
    for (const t of terms) {
      if (title.includes(t)) score += 3;
      else if (words.includes(t)) score += 1;
    }
    return { id: r.id, score };
  });
  const best = Math.max(...scored.map((s) => s.score));
  if (best < 2 && terms.length > 1) return [];
  return scored.filter((s) => s.score > 0 && s.score >= best / 2).sort((a, b) => b.score - a.score).slice(0, max).map((s) => s.id);
}

/** What a pasted text asks. */
export function answer(rules: Rule[], input: string): Answer {
  const text = input.trim();
  if (text.length > MAX_INPUT) return { kind: "error", message: "tooBig" };
  if (text.startsWith("{")) {
    let doc: unknown;
    try {
      doc = JSON.parse(text);
    } catch (e) {
      return { kind: "error", message: "badJson", detail: e instanceof Error ? e.message.slice(0, 200) : undefined };
    }
    const report = readReport(doc);
    return report ? { kind: "report", report } : { kind: "error", message: "notReport" };
  }
  const ids = [...new Set((text.match(/\bLP-[A-Z0-9]+-\d{3}\b/gi) ?? []).map((x) => x.toUpperCase()))].slice(0, 6);
  if (ids.length) return { kind: "rules", ids };
  const found = search(rules, text);
  return found.length ? { kind: "search", ids: found } : { kind: "error", message: "nothing" };
}

// ---- The share link -------------------------------------------------------
// `#s=` + base64url(deflate-raw(JSON)). It holds rule ids, severities, the
// grade and, only when asked, file paths and lines: never a snippet, the
// evidence, a question or anything else pasted. The part after `#` is not
// sent to the server by the browser.

export interface Shared { v: 1; ids?: string[]; g?: string | null; o?: number | null; hc?: number; f?: [string, string, string?, number?][] }

export function toShared(a: Answer, withPaths: boolean): Shared | null {
  if (a.kind === "rules" || a.kind === "search") return { v: 1, ids: a.ids };
  if (a.kind !== "report") return null;
  const r = a.report;
  const f: Shared["f"] = [];
  for (const g of r.groups) for (const h of g.hits) if (RULE_ID.test(h.rule)) f.push(withPaths && h.file ? [h.rule, h.sev, h.file, h.line] : [h.rule, h.sev]);
  return { v: 1, g: r.grade, o: r.overall, hc: r.hiddenCritical || undefined, f: f.slice(0, 500) };
}

export function fromShared(x: unknown): Answer | null {
  if (!x || typeof x !== "object") return null;
  const s = x as Record<string, unknown>;
  if (s.v !== 1) return null;
  if (Array.isArray(s.ids)) {
    const ids = s.ids.filter((i): i is string => typeof i === "string" && RULE_ID.test(i)).slice(0, 6);
    return ids.length ? { kind: "rules", ids } : null;
  }
  if (!Array.isArray(s.f)) return null;
  const hits: Hit[] = [];
  for (const e of s.f.slice(0, 500)) {
    if (!Array.isArray(e) || typeof e[0] !== "string" || !RULE_ID.test(e[0])) continue;
    hits.push({ rule: e[0], sev: sev(e[1]), file: str(e[2]), line: int(e[3]) });
  }
  const g = typeof s.g === "string" && GRADES.includes(s.g) ? s.g : null;
  const o = typeof s.o === "number" && s.o >= 0 && s.o <= 100 ? Math.round(s.o) : null;
  return { kind: "report", report: { grade: g, overall: o, total: hits.length, hiddenCritical: int(s.hc) ?? 0, groups: group(hits) } };
}

const toB64url = (bytes: Uint8Array) => {
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
};
const fromB64url = (s: string) => {
  const bin = atob(s.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
};
async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream): Promise<Uint8Array> {
  const out = new Response(new Blob([bytes as BlobPart]).stream().pipeThrough(stream));
  return new Uint8Array(await out.arrayBuffer());
}

export async function encode(s: Shared): Promise<string> {
  return toB64url(await pipe(new TextEncoder().encode(JSON.stringify(s)), new CompressionStream("deflate-raw")));
}

export async function decode(token: string): Promise<Answer | null> {
  if (!/^[A-Za-z0-9_-]{1,20000}$/.test(token)) return null;
  try {
    const bytes = await pipe(fromB64url(token), new DecompressionStream("deflate-raw"));
    if (bytes.length > 200_000) return null;
    return fromShared(JSON.parse(new TextDecoder().decode(bytes)));
  } catch {
    return null;
  }
}

/** `{n}` and `{id}` in a page string. */
export const fill = (s: string, v: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (m, k) => (k in v ? String(v[k]) : m));
