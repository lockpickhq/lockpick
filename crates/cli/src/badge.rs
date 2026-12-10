// SPDX-License-Identifier: AGPL-3.0-only
//! The grade as an SVG badge for a README (`lockpick report --format badge`).
//! Written locally from a saved report: no badge server, nothing leaves the
//! machine. The file holds only the grade, never a path or a finding.

use lockpick_report_schema as schema;

/// Background of the grade half, dark enough for white text (4.5:1).
fn color(grade: &str) -> &'static str {
    match grade {
        "A+" | "A" => "#1a7f37",
        "B" => "#4d7c0f",
        "C" => "#9a6700",
        "D" => "#bc4c00",
        "F" => "#b0261b",
        _ => "#57606a",
    }
}

/// The grade shown: one of the known letters, or a dash when the folder had
/// nothing to score (or the report holds something unexpected).
fn grade(doc: &schema::Report) -> &'static str {
    let g = doc.score.as_ref().map(|s| s.grade.as_str()).unwrap_or("");
    ["A+", "A", "B", "C", "D", "F"]
        .into_iter()
        .find(|k| *k == g)
        .unwrap_or("—")
}

pub fn svg(doc: &schema::Report) -> String {
    let g = grade(doc);
    let fill = color(g);
    // A critical hidden by the settings (an exception or a `[paths] ignore`
    // glob) marks the grade with `*` and says
    // why in the title: a good grade never stands alone over it.
    let (mark, label) = match doc.grade_note(doc.lang == "pt") {
        Some(note) => ("*", format!("lockpick: {g} {note}")),
        None => ("", format!("lockpick: {g}")),
    };
    // Fixed widths keep the file byte-for-byte stable for the same grade,
    // so a README badge only changes in a commit when the grade does.
    let (left, right) = (58, 32);
    let w = left + right;
    let (lx, rx) = (left * 5, (left * 2 + right) * 5);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="20" role="img" aria-label="{label}"><title>{label}</title><linearGradient id="s" x2="0" y2="100%"><stop offset="0" stop-color="#bbb" stop-opacity=".1"/><stop offset="1" stop-opacity=".1"/></linearGradient><clipPath id="r"><rect width="{w}" height="20" rx="3" fill="#fff"/></clipPath><g clip-path="url(#r)"><rect width="{left}" height="20" fill="#24292f"/><rect x="{left}" width="{right}" height="20" fill="{fill}"/><rect width="{w}" height="20" fill="url(#s)"/></g><g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" font-size="110"><text x="{lx}" y="140" transform="scale(.1)">lockpick</text><text x="{rx}" y="140" transform="scale(.1)" font-weight="bold">{g}{mark}</text></g></svg>
"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(score: Option<&str>) -> schema::Report {
        let mut doc: schema::Report = serde_json::from_str(
            r#"{"schema":"lockpick.report.v1","tool":{"name":"lockpick","version":"0.2.0","rules":"9f2c"},
              "lang":"en","root":".","status":"empty","project":{"detected":false,"markers":[]},
              "stats":{"files_scanned":0,"files_skipped":0,"rules_run":24,"duration_ms":3},
              "score":null,"summary":{"findings":0,"groups":0,
              "by_severity":{"critical":0,"high":0,"medium":0,"low":0,"info":0},"fixable":0}}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        doc.score = score.map(|g| schema::Score {
            overall: 50,
            grade: g.into(),
            categories: vec![],
        });
        doc
    }

    #[test]
    fn the_badge_shows_the_grade_and_nothing_else() {
        let s = svg(&report(Some("B")));
        assert!(s.starts_with("<svg") && s.contains(">B</text>"), "{s}");
        assert!(s.contains("#4d7c0f"));
        assert!(s.contains(r#"aria-label="lockpick: B""#));
        assert_eq!(s, svg(&report(Some("B"))), "stable bytes for one grade");
        assert!(!s.replace("http://www.w3.org/2000/svg", "").contains("http"));
    }

    #[test]
    fn no_score_or_an_odd_grade_shows_a_dash() {
        assert!(svg(&report(None)).contains(">—</text>"));
        assert!(svg(&report(Some("<script>"))).contains(">—</text>"));
        assert!(!svg(&report(Some("<script>"))).contains("<script"));
    }

    #[test]
    fn a_critical_hidden_by_an_exception_marks_the_grade() {
        let mut doc = report(Some("A+"));
        doc.hidden.push(schema::Hidden {
            kind: schema::HiddenKind::Exception,
            rule_id: Some("LP-SUPA-001".into()),
            path: Some("supabase/**".into()),
            fingerprint: None,
            reason: Some("moving".into()),
            expires: Some("2027-01-08".into()),
            count: 1,
            worst: Some(schema::Severity::Critical),
            critical: 1,
        });
        let s = svg(&doc);
        assert!(s.contains(">A+*</text>"), "{s}");
        assert!(
            s.contains(
                "<title>lockpick: A+ (with 1 critical finding hidden by an exception)</title>"
            ),
            "{s}"
        );
        assert!(!s.contains("supabase") && !s.contains("moving"), "{s}");
    }
}
