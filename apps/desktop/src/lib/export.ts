// SPDX-License-Identifier: AGPL-3.0-only
// The printable report (Report → Print), built from the same data as the
// screen. Every value is escaped, numbers and class names included. The saved
// HTML and PDF files are rendered in Rust by lockpick-report (export_report).
//
// Trusted Types (S18, S6 in 0.5; docs/adr/0002 section 5): with
// require-trusted-types-for 'script' in the CSP, raw strings cannot reach
// innerHTML. The `lockpick-report` policy lives here, private to this module,
// and only turns into TrustedHTML the exact string reportBody just built:
// anything else it is given throws. Its name is allow-listed in the CSP
// (trusted-types svelte-trusted-html lockpick-report), once.

import { fmtDate, fmtMs, pick, sevLabel, translate, type ArgsOf, type Key, type Lang } from "./i18n";
import { SEVERITIES, type Report } from "./types";

const esc = (v: string | number) =>
  String(v).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

/** A class name piece: letters, digits and dashes only. */
const cls = (s: string) => s.replace(/[^a-z0-9-]/gi, "");

type Policy = { createHTML(s: string): unknown };
type Factory = { createPolicy(name: string, rules: { createHTML(s: string): string }): Policy };
let policy: Policy | null | undefined;
/** The one string the policy may turn into TrustedHTML right now. */
let minting: string | null = null;

/** The printable report as TrustedHTML where Trusted Types exist, else the string. */
export function reportHtml(r: Report, lang: Lang): string {
  if (policy === undefined) {
    const tt = (globalThis as { trustedTypes?: Factory }).trustedTypes;
    policy = tt
      ? tt.createPolicy("lockpick-report", {
          createHTML: (s) => {
            if (minting === null || s !== minting) throw new TypeError("lockpick-report: not a report");
            return s;
          },
        })
      : null;
  }
  const html = reportBody(r, lang);
  if (!policy) return html;
  minting = html;
  try {
    // TrustedHTML is accepted wherever a string is; Svelte's {@html} passes it on.
    return policy.createHTML(html) as string;
  } finally {
    minting = null;
  }
}

export function reportBody(r: Report, lang: Lang): string {
  const t = <K extends Key>(k: K, ...v: ArgsOf<K>) => translate(lang, k, ...v);
  const g = cls(r.grade.replace("+", "p"));
  const counts = SEVERITIES.filter((s) => s !== "info" || r.counts.info)
    .map((s) => `<span class="rp-${cls(s)}">${esc(sevLabel(lang, s))}: ${esc(r.counts[s])}</span>`)
    .join("");
  const findings = r.findings
    .map((f) => {
      const code = f.snippet
        .map((l) => {
          const line = `${esc(String(l.line).padStart(4))}  ${esc(l.text)}`;
          return l.highlight ? `<span class="rp-hl">${line}</span>` : `${line}\n`;
        })
        .join("");
      const section = (title: string, body: string) => `<h3>${esc(title)}</h3>${body}`;
      return `<section class="rp-f">
  <div class="rp-meta"><span class="rp-sev rp-${cls(f.severity)}">${esc(sevLabel(lang, f.severity))}</span><span>${esc(f.rule_id)}</span><span>${esc(f.category)}</span>${f.client_exposed ? `<span>${esc(t("report.browser"))}</span>` : ""}</div>
  <h2>${esc(pick(lang, f.title))}${f.message ? `: ${esc(pick(lang, f.message))}` : ""}</h2>
  <p class="rp-loc">${esc(f.file)}:${esc(f.line)}</p>
  ${section(t("f.what"), `<p>${esc(pick(lang, f.explain))}</p>`)}
  ${section(t("f.where"), `<pre>${code}</pre>`)}
  ${f.evidence ? section(t("f.proof"), `<pre>${esc(pick(lang, f.evidence))}</pre><p class="rp-privacy">${esc(t("f.proofNote"))}</p>`) : ""}
  ${section(t("f.attack"), `<p>${esc(pick(lang, f.attack))}</p>`)}
  ${section(t("f.fix"), `<p>${esc(pick(lang, f.fix))}</p>`)}
</section>`;
    })
    .join("\n");
  return `<main class="rp">
<header class="rp-head">
  <div>
    <div class="rp-brand">■ lockpick</div>
    <h1>${esc(t("report.title"))}: ${esc(r.project_name)}</h1>
    <p class="rp-sub">${esc(r.root)} · ${esc(fmtDate(lang, r.scanned_at))}</p>
    <div class="rp-counts">${counts}</div>
    <p class="rp-sub">${esc(
      r.findings.length
        ? t("report.summary", { n: r.findings.length, files: r.files_scanned, ms: fmtMs(lang, r.duration_ms) })
        : t("report.clean", { rules: r.rules_run }),
    )}</p>
  </div>
  <div class="rp-grade rp-g-${g}"><b>${esc(r.grade)}</b><span>${esc(r.score)}/100</span></div>
</header>
${findings || `<p class="rp-f">${esc(t("report.cleanNote"))}</p>`}
<footer class="rp-foot">Lockpick ${esc(r.engine_version)} · ${esc(t("status.offline"))} · github.com/lockpickhq/lockpick</footer>
</main>`;
}
