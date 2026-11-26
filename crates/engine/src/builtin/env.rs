// SPDX-License-Identifier: AGPL-3.0-only
//! `.env` files with secrets that are (or will be) committed to git.

use crate::i18n::L;
use crate::model::Finding;
use crate::project::{FileKind, Project};
use crate::rule::CompiledRule;
use crate::scan::new_finding;
use crate::secrets;
use regex::Regex;
use std::sync::OnceLock;

/// Does this variable name usually hold a secret?
pub fn is_sensitive_name(name: &str) -> bool {
    static RES: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (strong, weak, public) = RES.get_or_init(|| {
        (
            Regex::new(r"(?i)SECRET|PRIVATE|PASSWORD|PASSWD|SERVICE_ROLE|DATABASE_URL|_DSN|CREDENTIAL|ACCESS_KEY").unwrap(),
            Regex::new(r"(?i)TOKEN|API_?KEY|_KEY$").unwrap(),
            Regex::new(r"(?i)ANON|PUBLISHABLE|PUBLIC_KEY|FIREBASE|MAPBOX|SITE_KEY|GOOGLE_MAPS|MEASUREMENT|_URL$").unwrap(),
        )
    });
    strong.is_match(name) || (weak.is_match(name) && !public.is_match(name))
}

pub fn committed_env(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let line_re =
        Regex::new(r"(?m)^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$").unwrap();
    let mut out = Vec::new();
    for f in project
        .files
        .iter()
        .filter(|f| f.kind == FileKind::Env && f.committed && !f.in_bundle)
    {
        let mut names = Vec::new();
        let mut first = None;
        for c in line_re.captures_iter(&f.content) {
            let name = &c[1];
            let value = c[2].trim().trim_matches(['"', '\'']);
            if value.len() < 8 || secrets::is_placeholder(value) || !is_sensitive_name(name) {
                continue;
            }
            first.get_or_insert(c.get(0).unwrap().start());
            names.push(name.to_string());
        }
        let Some(at) = first else { continue };
        let mut finding = new_finding(rule, f, at, None);
        let list = names.join(", ");
        finding.message = Some(L::new(
            format!("`{}` is committed to git with: {list}.", f.rel),
            format!("`{}` vai para o git com: {list}.", f.rel),
        ));
        finding.meta.insert("vars".into(), list);
        out.push(finding);
    }
    out
}
