// SPDX-License-Identifier: AGPL-3.0-only
// The PDF report. Everything it shows comes from /data.json (the view built in
// src/model.rs), read as data: no text from a report is evaluated as markup.
// Colors are the light theme of packages/tokens (paper is light); type is Geist.

#let d = json("/data.json")
#let w = d.words

// ---------- tokens (light) ----------
#let fg = rgb("#111111")
#let fg2 = rgb("#4f4f4f")
#let fg3 = rgb("#626260")
#let hair = rgb("#e4e4e1")
#let hair2 = rgb("#d2d2ce")
#let bg1 = rgb("#f6f6f4")
#let bg2 = rgb("#f1f1ef")
#let ok = rgb("#0b6a2e")
#let del = rgb("#b62424")
#let del-bg = rgb(182, 36, 36, 18)
#let sev = (
  critical: rgb("#b62424"),
  high: rgb("#9c4900"),
  medium: rgb("#7c5913"),
  low: rgb("#5a5a5a"),
  info: rgb("#2f6299"),
)
#let cat = (
  data: rgb("#1f5fbf"),
  secrets: rgb("#7a3fc0"),
  auth: rgb("#0f6e66"),
  payments: rgb("#3b7212"),
  dependencies: rgb("#9e3076"),
  config: rgb("#4a5868"),
  ai-cost: rgb("#5a6510"),
  privacy: rgb("#4549b8"),
  other: rgb("#5a5a5a"),
)
#let tone = (a: ok, b: sev.info, c: sev.medium, d: sev.high, f: sev.critical)
#let sans = "Geist"
#let mono = "Geist Mono"

#let brand = d.brand
#let accent = if brand != none and brand.accent != none { rgb(brand.accent) } else { fg }
#let is-pt = d.lang == "pt-BR"
#let title = if d.project != none { d.project } else { w.report }

#set document(
  title: d.doc_title,
  author: if brand != none { brand.agency } else { "Lockpick" },
  keywords: ("security", "lockpick", "lockpick.report.v1"),
  date: if d.date_iso != none {
    let p = d.date_iso.split("-").map(int)
    datetime(year: p.at(0), month: p.at(1), day: p.at(2))
  } else { none },
)
#set text(
  font: sans,
  size: 9.5pt,
  fill: fg,
  lang: if is-pt { "pt" } else { "en" },
  region: if is-pt { "br" } else { none },
  hyphenate: false,
)
#set par(leading: 0.62em, spacing: 1.1em, justify: false)
#set block(spacing: 1.1em)
#show link: set text(fill: fg2)

// ---------- small parts ----------
#let eyebrow(s, fill: fg3) = text(font: mono, size: 8pt, fill: fill, tracking: 0.02em, s)
#let sq(c, size: 6pt) = box(width: size, height: size, fill: c, baseline: -0.5pt)
#let tag(body, stroke: hair2, fill: fg2) = box(
  stroke: 0.6pt + stroke,
  inset: (x: 4pt, y: 3pt),
  text(font: mono, size: 7.5pt, fill: fill, body),
)
#let rich(spans) = {
  for s in spans {
    if s.code {
      box(fill: bg2, inset: (x: 2pt), outset: (y: 2pt), text(font: mono, size: 0.88em, s.text))
    } else {
      s.text
    }
  }
}
#let cells(score, c) = {
  let on = calc.floor((calc.min(score, 100) + 2) / 5)
  grid(
    columns: (1fr,) * 20,
    column-gutter: 2.5pt,
    ..range(20).map(i => rect(width: 100%, height: 7pt, fill: if i < on { c } else { hair2 }, stroke: none))
  )
}
#let bar(tenths, c) = box(width: 100%, height: 3pt, fill: hair, {
  place(left + top, rect(width: calc.min(tenths, 1000) / 1000 * 100%, height: 3pt, fill: c, stroke: none))
})
#let lockup(height) = image("/lockup.svg", height: height, alt: "Lockpick")
#let check() = box(width: 9pt, height: 7pt, baseline: -0.5pt, curve(
  stroke: 1.2pt + ok,
  curve.move((0.5pt, 3.5pt)),
  curve.line((3.5pt, 6.5pt)),
  curve.line((8.5pt, 0.5pt)),
))
#let rule() = line(length: 100%, stroke: 0.6pt + hair)

// ---------- headings ----------
#show heading: set text(font: mono, weight: "regular", fill: fg)
#show heading.where(level: 1): it => {
  pagebreak(weak: true)
  block(below: 18pt, {
    text(size: 20pt, tracking: -0.03em, it.body)
  })
}
// Level 2 is a rule's title, or (not in the outline) a small label inside a section.
#show heading.where(level: 2): it => if it.outlined {
  block(above: 0pt, below: 8pt, text(font: sans, weight: "medium", size: 13pt, tracking: -0.01em, it.body))
} else {
  block(above: 16pt, below: 8pt, eyebrow(it.body))
}
#let sub(s) = heading(level: 2, outlined: false, bookmarked: false, s)

// ---------- page ----------
#set page(
  paper: "a4",
  margin: (x: 18mm, top: 22mm, bottom: 20mm),
  header: context {
    if counter(page).get().first() > 1 {
      set text(font: mono, size: 7.5pt, fill: fg3)
      grid(
        columns: (1fr, auto),
        align(left + horizon, if brand != none { brand.agency } else { lockup(7pt) }),
        align(right + horizon, title),
      )
      v(-4pt)
      line(length: 100%, stroke: 0.6pt + hair)
    }
  },
  footer: context {
    if counter(page).get().first() > 1 {
      set text(font: mono, size: 7.5pt, fill: fg3)
      grid(
        columns: (1fr, auto),
        align(left, [#w.generated #d.tool]),
        align(right, [#w.page #counter(page).display() / #counter(page).final().first()]),
      )
    }
  },
)

// ================= cover =================
#place(top + left, dx: -18mm, dy: -22mm, rect(width: 210mm, height: 5pt, fill: accent, stroke: none))
#grid(
  columns: (1fr, auto),
  align(left + horizon, {
    if brand != none {
      if brand.logo_ext != none {
        image("/logo." + brand.logo_ext, height: 26pt, alt: brand.agency)
      } else {
        text(size: 13pt, weight: "medium", brand.agency)
      }
    } else {
      lockup(13pt)
    }
  }),
  align(right + horizon, {
    if brand != none and not brand.white_label { lockup(9pt) }
  }),
)

#v(64pt)
#eyebrow(if d.date != none { w.report + " · " + d.date } else { w.report })
#v(10pt)
#block(text(font: mono, size: 34pt, tracking: -0.04em, weight: "regular", title))
#if brand != none {
  v(4pt)
  text(size: 11pt, fill: fg2, {
    w.prepared_by + " "
    text(fill: fg, weight: "medium", brand.agency)
    if brand.client != none {
      " " + w.prepared_for + " "
      text(fill: fg, weight: "medium", brand.client)
    }
  })
}

#v(40pt)
#grid(
  columns: (1fr, 168pt),
  column-gutter: 28pt,
  {
    let bar-color = if d.verdict_level == "critical" { sev.critical } else if d.verdict_level == "high" { sev.high } else if d.verdict_level == "ok" { ok } else { hair2 }
    block(stroke: (left: 1.5pt + bar-color), inset: (left: 12pt, y: 2pt), text(size: 12.5pt, d.verdict))
    if d.lines.len() > 0 {
      v(6pt)
      set text(fill: fg2, size: 10pt)
      list(marker: text(fill: fg3, "–"), indent: 13pt, ..d.lines)
    }
  },
  block(stroke: 0.6pt + hair2, fill: bg1, inset: 14pt, width: 100%, {
    eyebrow(w.overall)
    v(8pt)
    if d.score != none {
      let c = tone.at(d.score.tone)
      grid(
        columns: (1fr, auto),
        align(left + bottom, text(font: mono, size: 60pt, fill: c, tracking: -0.06em, d.score.grade)),
        align(right + bottom, text(font: mono, size: 9pt, fill: fg3, [#text(size: 15pt, fill: fg, str(d.score.overall))/100])),
      )
      v(6pt)
      cells(d.score.overall, c)
      if d.score.note != none {
        v(6pt)
        text(font: mono, size: 8pt, fill: tone.at("f"), d.score.note)
      }
    } else {
      text(font: mono, size: 60pt, fill: fg3, "—")
    }
    if not d.empty {
      v(14pt)
      eyebrow(w.severities)
      v(4pt)
      for s in d.severities {
        let dim = s.count == 0
        grid(
          columns: (10pt, 1fr, auto),
          align: horizon,
          inset: (y: 4.5pt),
          sq(sev.at(s.id).transparentize(if dim { 65% } else { 0% })),
          text(size: 9pt, fill: if dim { fg3 } else { fg2 }, s.label),
          text(font: mono, size: 9pt, fill: if dim { fg3 } else { fg }, str(s.count)),
        )
      }
    }
  }),
)

#place(bottom + left, {
  set text(font: mono, size: 7.5pt, fill: fg3)
  rule()
  v(2pt)
  grid(
    columns: (1fr, 1fr, 1fr),
    column-gutter: 12pt,
    ..d.technical.slice(0, calc.min(3, d.technical.len())).map(r => [#r.label\ #text(fill: fg2, r.value)])
  )
})

// ================= summary =================
#if not d.empty {
  heading(level: 1, w.summary)

  if d.categories.len() > 0 {
    sub(w.categories)
    grid(
      columns: (1fr, 1fr, 1fr),
      stroke: 0.6pt + hair,
      ..d.categories.map(c => block(inset: 11pt, width: 100%, breakable: false, {
        grid(
          columns: (1fr, auto),
          align(left + horizon, text(weight: "medium", size: 10pt, [#sq(cat.at(c.id)) #h(3pt) #c.label])),
          align(right + horizon, tag(c.grade, stroke: tone.at(c.tone).transparentize(50%), fill: tone.at(c.tone))),
        )
        v(1pt)
        text(size: 8pt, fill: fg3, c.blurb)
        v(6pt)
        text(font: mono, size: 8.5pt, fill: fg3, [#text(size: 22pt, fill: fg, tracking: -0.04em, str(c.score))/100])
        v(2pt)
        bar(c.tenths, cat.at(c.id))
        v(4pt)
        text(font: mono, size: 7.5pt, fill: fg3, if c.worst != none {
          [#c.findings · #text(fill: sev.at(c.worst), lower(c.worst_label))]
        } else { w.no_findings })
      }))
    )
    v(8pt)
    block(width: 85%, text(size: 8.5pt, fill: fg3, [#text(fill: fg2, weight: "medium", w.method). #d.method_note]))
  }

  if d.priorities.len() > 0 {
    sub(w.start_here)
    rule()
    for (i, p) in d.priorities.enumerate() {
      block(above: 0pt, below: 0pt, inset: (y: 8pt), breakable: false, grid(
        columns: (22pt, 1fr),
        text(font: mono, size: 8pt, fill: fg3, if i < 9 { "0" + str(i + 1) } else { str(i + 1) }),
        {
          link(label(p.anchor), text(size: 10.5pt, p.title))
          linebreak()
          text(font: mono, size: 7.5pt, fill: fg3, [#text(fill: sev.at(p.severity), p.severity_label) · #p.rule_id · ×#p.count])
        },
      ))
      rule()
    }
  }
} else {
  heading(level: 1, w.summary)
  text(size: 11pt, d.verdict)
  v(4pt)
  for l in d.lines { par(text(fill: fg2, l)) }
}

// ================= findings =================
#if d.groups.len() > 0 {
  heading(level: 1, w.findings)
  sub(w.index)
  rule()
  for g in d.groups {
    block(above: 0pt, below: 0pt, inset: (y: 6pt), breakable: false, grid(
      columns: (52pt, 78pt, 1fr, auto),
      column-gutter: 8pt,
      text(font: mono, size: 7.5pt, fill: sev.at(g.severity), g.severity_label),
      text(font: mono, size: 7.5pt, fill: fg3, g.rule_id),
      link(label(g.anchor), text(size: 9pt, g.title)),
      text(font: mono, size: 7.5pt, fill: fg3, "×" + str(g.count)),
    ))
    rule()
  }

  for g in d.groups {
    v(22pt)
    block(breakable: false, below: 10pt, {
      {
        set box(baseline: 0pt)
        tag(g.severity_label, stroke: sev.at(g.severity).transparentize(50%), fill: sev.at(g.severity))
        h(3pt)
        tag(g.rule_id)
        h(3pt)
        tag([#sq(cat.at(g.category), size: 5pt) #h(1pt) #g.category_label])
        h(3pt)
        tag(g.count_label)
        if g.autofix {
          h(3pt)
          tag(w.autofix, stroke: ok.transparentize(50%), fill: ok)
        }
      }
      v(8pt)
      [#heading(level: 2, g.title) #label(g.anchor)]
    })
    for (lbl, body) in ((w.what, g.explain), (w.attack, g.attack), (w.fix, g.fix)) {
      grid(
        columns: (92pt, 1fr),
        column-gutter: 12pt,
        eyebrow(lbl),
        text(fill: fg2, rich(body)),
      )
    }
    v(4pt)
    eyebrow(w.where_ + " · " + g.count_label)
    for loc in g.locations {
      // The inset keeps the filled rows inside the card's hairline.
      block(stroke: 0.6pt + hair, inset: 0.6pt, width: 100%, above: 6pt, below: 6pt, breakable: true, {
        block(fill: bg2, width: 100%, inset: (x: 9pt, y: 6pt), below: 0pt, {
          set text(font: mono, size: 7.5pt)
          grid(
            columns: (1fr, auto),
            column-gutter: 8pt,
            text(fill: fg, loc.at),
            text(fill: fg3, {
              if loc.client_exposed { text(fill: sev.high, w.browser) + " · " }
              loc.confidence
            }),
          )
        })
        if loc.detail.len() > 0 {
          block(inset: (x: 9pt, y: 6pt), above: 0pt, below: 0pt, width: 100%, stroke: (top: 0.6pt + hair), text(size: 8.5pt, fill: fg2, rich(loc.detail)))
        }
        if loc.snippet.len() > 0 {
          let width = calc.max(..loc.snippet.map(l => str(l.line).len()))
          block(fill: bg1, width: 100%, inset: (y: 6pt), above: 0pt, below: 0pt, stroke: (top: 0.6pt + hair), {
            set text(font: mono, size: 7.5pt)
            set par(leading: 0.5em)
            for l in loc.snippet {
              block(
                above: 0pt, below: 0pt, width: 100%,
                fill: if l.highlight { del-bg } else { none },
                stroke: (left: 1.5pt + if l.highlight { del } else { bg1 }),
                inset: (left: 7pt, right: 9pt, y: 2pt),
                grid(
                  columns: (width * 5pt + 8pt, 1fr),
                  align(right, text(fill: fg3, str(l.line))),
                  pad(left: 8pt, text(fill: fg, l.text)),
                ),
              )
            }
          })
        }
        if loc.evidence != none {
          block(inset: (x: 9pt, y: 7pt), above: 0pt, below: 0pt, width: 100%, stroke: (top: 0.6pt + hair), {
            eyebrow(w.proof)
            v(2pt)
            text(font: mono, size: 7.5pt, rich(loc.evidence))
          })
        }
        if loc.why.len() > 0 {
          block(inset: (x: 9pt, y: 7pt), above: 0pt, below: 0pt, width: 100%, stroke: (top: 0.6pt + hair), {
            eyebrow(w.why_found)
            v(2pt)
            set text(size: 8pt, fill: fg2)
            list(..loc.why.map(l => rich(l)))
          })
        }
      })
    }
    if g.references.len() > 0 {
      v(2pt)
      text(font: mono, size: 7.5pt, fill: fg3, {
        w.refs + "  "
        g.references.map(r => if r.link { link(r.url, r.label) } else { r.label }).join("  ·  ")
      })
    }
  }
}

// ================= fixed =================
#if d.fixed.len() > 0 {
  heading(level: 1, w.fixed)
  text(fill: fg2, w.fixed_note)
  v(6pt)
  rule()
  for f in d.fixed {
    block(above: 0pt, below: 0pt, inset: (y: 6pt), breakable: false, grid(
      columns: (14pt, 78pt, 1fr, auto),
      column-gutter: 6pt,
      check(),
      text(font: mono, size: 7.5pt, fill: fg3, f.rule_id),
      text(size: 9pt, f.title),
      if f.file != none { text(font: mono, size: 7.5pt, fill: fg3, f.file) },
    ))
    rule()
  }
}

// ================= appendix =================
#heading(level: 1, w.appendix)
#sub(w.technical)
#rule()
#for r in d.technical {
  block(above: 0pt, below: 0pt, inset: (y: 5pt), grid(
    columns: (130pt, 1fr),
    text(size: 9pt, fill: fg3, r.label),
    if r.mono { text(font: mono, size: 8pt, r.value) } else { text(size: 9pt, r.value) },
  ))
  rule()
}
#if d.attestation != none {
  sub(w.attestation)
  text(size: 8.5pt, fill: fg2, w.attestation_note)
  v(4pt)
  block(stroke: 0.6pt + hair, fill: bg1, inset: 8pt, width: 100%, text(font: mono, size: 8pt, d.attestation))
}
#if d.skipped.len() > 0 {
  sub(w.skipped)
  text(size: 8.5pt, fill: fg2, w.skipped_note)
  v(4pt)
  rule()
  for s in d.skipped {
    block(above: 0pt, below: 0pt, inset: (y: 5pt), grid(
      columns: (1fr, auto),
      text(font: mono, size: 8pt, s.path),
      text(size: 8.5pt, fill: fg3, s.reason),
    ))
    rule()
  }
}
#if d.hidden.len() > 0 {
  sub(w.hidden)
  text(size: 8.5pt, fill: fg2, w.hidden_note)
  v(4pt)
  rule()
  for x in d.hidden {
    block(above: 0pt, below: 0pt, inset: (y: 5pt), grid(
      columns: (1fr, auto),
      text(font: mono, size: 8pt, x.what),
      text(size: 8.5pt, fill: fg3, x.count),
    ))
    if x.why != "" { block(above: 0pt, below: 4pt, text(size: 8.5pt, fill: fg2, x.why)) }
    rule()
  }
}
#if d.notices.len() > 0 {
  sub(w.notices)
  for n in d.notices {
    block(above: 4pt, below: 4pt, text(size: 8.5pt, fill: fg2, n))
  }
}
#if d.groups.len() == 0 and not d.empty and d.hidden_total == 0 and d.notices.len() == 0 {
  v(12pt)
  text(size: 8.5pt, fill: fg2, w.clean_note)
}
