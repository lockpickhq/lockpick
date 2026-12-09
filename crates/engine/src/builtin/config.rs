// SPDX-License-Identifier: AGPL-3.0-only
//! Hosting and framework configuration checks.

use crate::i18n::L;
use crate::model::Finding;
use crate::project::{Project, SERVED_DIRS};
use crate::rule::CompiledRule;
use crate::scan::new_finding;
use std::collections::BTreeMap;

/// `.env` files or `.git` folders inside folders served as static files.
pub fn public_dotfiles(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let mut out = Vec::new();
    for f in &project.files {
        let parts: Vec<&str> = f.rel.split('/').collect();
        let served = parts[..parts.len() - 1]
            .iter()
            .any(|p| SERVED_DIRS.contains(p));
        let name = f.name().to_ascii_lowercase();
        if served && (name == ".env" || name.starts_with(".env.") || name == ".git-credentials") {
            let mut finding = new_finding(rule, f, 0, None);
            let url = served_url(&f.rel);
            finding.message = Some(L::new(
                format!("`{}` is published with your site.", f.rel),
                format!("`{}` é publicado junto com o seu site.", f.rel),
            ));
            finding.evidence = Some(L::new(
                format!("Anyone can download it: curl https://<your-site>{url}"),
                format!("Qualquer pessoa pode baixá-lo: curl https://<seu-site>{url}"),
            ));
            out.push(finding);
        }
    }
    for dir in &project.served_git_dirs {
        let rel = format!("{dir}/.git");
        let url = served_url(&format!("{rel}/config"));
        out.push(Finding {
            rule_id: rule.rule.id.clone(),
            severity: rule.rule.severity,
            file: rel.clone(),
            line: 1,
            column: 1,
            snippet: Vec::new(),
            message: Some(L::new(
                format!("A whole git repository (`{rel}`) is published with your site."),
                format!("Um repositório git inteiro (`{rel}`) é publicado junto com o seu site."),
            )),
            evidence: Some(L::new(
                format!("Attackers download it and rebuild your source code and history: curl https://<your-site>{url}"),
                format!("Atacantes baixam e reconstroem seu código e histórico: curl https://<seu-site>{url}"),
            )),
            client_exposed: true,
            confidence: Default::default(),
            why: Vec::new(),
            fingerprint: String::new(),
            meta: BTreeMap::new(),
        });
    }
    out
}

/// `/public/.env` -> `/.env` (the served URL path).
fn served_url(rel: &str) -> String {
    let parts: Vec<&str> = rel.split('/').collect();
    let idx = parts
        .iter()
        .position(|p| SERVED_DIRS.contains(p))
        .map(|i| i + 1)
        .unwrap_or(0);
    format!("/{}", parts[idx..].join("/"))
}

const ANCHORS: &[&str] = &[
    "next.config.",
    "vercel.json",
    "netlify.toml",
    "firebase.json",
    "vite.config.",
];

const HEADER_FILES: &[&str] = &[
    "next.config.",
    "vercel.json",
    "netlify.toml",
    "_headers",
    "firebase.json",
    "middleware.",
    "staticwebapp.config.json",
    "nginx.conf",
    "server.",
];

/// Missing browser security headers in hosting/framework config.
pub fn security_headers(rule: &CompiledRule, project: &Project) -> Vec<Finding> {
    let cfg = |f: &&crate::project::SourceFile, names: &[&str]| {
        !f.in_bundle
            && !f.rel.split('/').any(|p| p == "node_modules")
            && names.iter().any(|n| f.name().starts_with(n))
    };
    let anchor = ANCHORS.iter().find_map(|a| {
        project
            .files
            .iter()
            .filter(|f| cfg(f, &[a]) && f.rel.matches('/').count() <= 1)
            .min_by_key(|f| f.rel.len())
    });
    let Some(anchor) = anchor else {
        return Vec::new(); // not a web app we know how to configure
    };
    let text: String = project
        .files
        .iter()
        .filter(|f| cfg(f, HEADER_FILES))
        .map(|f| f.content.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("\n");
    if text.contains("helmet(") {
        return Vec::new();
    }
    let mut missing = Vec::new();
    if !text.contains("content-security-policy") {
        missing.push("Content-Security-Policy");
    }
    if !text.contains("x-frame-options") && !text.contains("frame-ancestors") {
        missing.push("X-Frame-Options");
    }
    if !text.contains("x-content-type-options") {
        missing.push("X-Content-Type-Options");
    }
    if missing.is_empty() {
        return Vec::new();
    }
    let list = missing.join(", ");
    let mut f = new_finding(rule, anchor, 0, None);
    f.message = Some(L::new(
        format!("Missing headers: {list}."),
        format!("Cabeçalhos ausentes: {list}."),
    ));
    f.meta.insert("missing".into(), list);
    vec![f]
}
