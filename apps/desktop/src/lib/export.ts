// SPDX-License-Identifier: AGPL-3.0-only
// The standalone report (HTML export and PDF print), built from the same data
// as the screen. Every value is escaped; the file has no scripts.

import reportCss from "./report.css?raw";
import { fmtDate, fmtMs, pick, sevLabel, translate, type Lang } from "./i18n";
import { SEVERITIES, type Report } from "./types";

const esc = (s: string) =>
  s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

export function reportBody(r: Report, lang: Lang): string {
  const t = (k: Parameters<typeof translate>[1], v?: Record<string, string | number>) => translate(lang, k, v);
  const g = r.grade.replace("+", "p");
  const counts = SEVERITIES.filter((s) => s !== "info" || r.counts.info)
    .map((s) => `<span class="rp-${s}">${esc(sevLabel(lang, s))}: ${r.counts[s]}</span>`)
    .join("");
  const findings = r.findings
    .map((f) => {
      const code = f.snippet
        .map((l) => {
          const line = `${String(l.line).padStart(4)}  ${esc(l.text)}`;
          return l.highlight ? `<span class="rp-hl">${line}</span>` : `${line}\n`;
        })
        .join("");
      const section = (title: string, body: string) => `<h3>${esc(title)}</h3>${body}`;
      return `<section class="rp-f">
  <div class="rp-meta"><span class="rp-sev rp-${f.severity}">${esc(sevLabel(lang, f.severity))}</span><span>${esc(f.rule_id)}</span><span>${esc(f.category)}</span>${f.client_exposed ? `<span>${esc(t("report.browser"))}</span>` : ""}</div>
  <h2>${esc(pick(lang, f.title))}${f.message ? `: ${esc(pick(lang, f.message))}` : ""}</h2>
  <p class="rp-loc">${esc(f.file)}:${f.line}</p>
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
  <div class="rp-grade rp-g-${g}"><b>${esc(r.grade)}</b><span>${r.score}/100</span></div>
</header>
${findings || `<p class="rp-f">${esc(t("report.cleanNote"))}</p>`}
<footer class="rp-foot">Lockpick ${esc(r.engine_version)} · ${esc(t("status.offline"))} · github.com/lockpickhq/lockpick</footer>
</main>`;
}

export function buildHtml(r: Report, lang: Lang): string {
  return `<!doctype html>
<html lang="${lang === "pt" ? "pt-BR" : "en"}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>Lockpick · ${esc(r.project_name)} · ${esc(r.grade)}</title>
<style>body{margin:0;background:#fff}${reportCss}</style>
</head>
<body>
${reportBody(r, lang)}
</body>
</html>`;
}
