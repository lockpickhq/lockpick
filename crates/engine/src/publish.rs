// SPDX-License-Identifier: AGPL-3.0-only
//! "Can I publish?" (N5): a short check before a deploy, answered yes or no
//! with what is missing. A view of the report with no rule of its own: each
//! item is a set of findings the scan already reports.

use crate::i18n::L;
use crate::model::{Category, Finding, Report, Severity};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckId {
    /// No critical problem open.
    NoCritical,
    /// No secret in the code the browser downloads.
    NoBrowserSecret,
    /// No `.env` (or `.git`) published with the site, as in `public/`.
    EnvNotPublic,
    /// Every table has RLS on; Firebase rules are not open to everyone.
    DatabaseLocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CheckStatus {
    Pass,
    Fail,
    /// Nothing in the project this item is about (no database, say).
    NotApplicable,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublishItem {
    pub id: CheckId,
    pub status: CheckStatus,
    pub title: L,
    /// What is missing, when the item fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<L>,
    /// Fingerprints of the findings that fail it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublishCheck {
    /// Yes: every item passes or does not apply, in a folder that is a project.
    pub ready: bool,
    pub items: Vec<PublishItem>,
    /// What the answer cannot see: problems the settings hide, files the scan
    /// could not read. They do not change the answer; the person reads them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<L>,
}

/// Rules that put a secret in the browser whatever file they are in.
const BROWSER_SECRET_RULES: &[&str] = &["LP-SEC-009", "LP-AI-002", "LP-SUPA-003"];
/// `.env` or `.git` published with the site.
const PUBLIC_ENV_RULES: &[&str] = &["LP-CFG-002"];
/// A table without RLS, a view around it, Firebase rules open to everyone.
const DATABASE_RULES: &[&str] = &["LP-SUPA-001", "LP-SUPA-004", "LP-FB-001", "LP-FB-003"];
/// Files that say the project has a Firebase database.
const FIREBASE_MARKERS: &[&str] = &["firestore.rules", "database.rules.json", "firebase.json"];

fn browser_secret(r: &Report, f: &Finding) -> bool {
    BROWSER_SECRET_RULES.contains(&f.rule_id.as_str())
        || (f.client_exposed
            && matches!(
                r.category_of(&f.rule_id),
                Category::Secrets | Category::AiCost
            ))
}

/// The answer for one scan.
pub fn can_publish(r: &Report) -> PublishCheck {
    let of = |pick: &dyn Fn(&Finding) -> bool| -> Vec<String> {
        r.findings
            .iter()
            .filter(|f| pick(f))
            .map(|f| f.fingerprint.clone())
            .collect()
    };
    let has_database = r.stats.tables > 0
        || r.project.as_ref().is_some_and(|p| {
            p.markers.iter().any(|m| {
                let name = m.rsplit('/').next().unwrap_or(m);
                FIREBASE_MARKERS.contains(&name) || m.ends_with("supabase/config.toml")
            })
        });

    let item = |id, title: L, missing: L, findings: Vec<String>, applies: bool| PublishItem {
        id,
        status: if !findings.is_empty() {
            CheckStatus::Fail
        } else if applies {
            CheckStatus::Pass
        } else {
            CheckStatus::NotApplicable
        },
        missing: (!findings.is_empty()).then(|| {
            let n = findings.len().to_string();
            missing.fill(&[("n", &n)])
        }),
        title,
        findings,
    };

    let project = r.is_project();
    let database = of(&|f| DATABASE_RULES.contains(&f.rule_id.as_str()));
    let applies_db = project && (has_database || !database.is_empty());
    let items = vec![
        item(
            CheckId::NoCritical,
            L::new("No critical problem open", "Nenhum problema crítico aberto"),
            L::new(
                "Fix the critical problems first. Places still open: {n}.",
                "Corrija antes os problemas críticos. Lugares em aberto: {n}.",
            ),
            of(&|f| f.severity == Severity::Critical),
            project,
        ),
        item(
            CheckId::NoBrowserSecret,
            L::new(
                "No secret in the code the browser downloads",
                "Nenhum segredo no código que vai para o navegador",
            ),
            L::new(
                "Take the keys out of the browser code and rotate them. Found: {n}.",
                "Tire as chaves do código do navegador e troque-as. Encontradas: {n}.",
            ),
            of(&|f| browser_secret(r, f)),
            project,
        ),
        item(
            CheckId::EnvNotPublic,
            L::new(".env files out of public/", "Arquivos .env fora de public/"),
            L::new(
                "Move the .env files out of the published folders. Found: {n}.",
                "Tire os arquivos .env das pastas publicadas. Encontrados: {n}.",
            ),
            of(&|f| PUBLIC_ENV_RULES.contains(&f.rule_id.as_str())),
            project,
        ),
        item(
            CheckId::DatabaseLocked,
            L::new("Database locked (RLS on)", "Banco protegido (RLS ligada)"),
            L::new(
                "Turn on RLS on every table, or close the database rules. Open: {n}.",
                "Ligue a RLS em todas as tabelas ou feche as regras do banco. Em aberto: {n}.",
            ),
            database,
            applies_db,
        ),
    ];

    let mut notes = Vec::new();
    if !project {
        notes.push(L::new(
            "This folder does not look like a project: there is nothing to check.",
            "Esta pasta não parece um projeto: não há o que verificar.",
        ));
    }
    let hidden_critical: usize = r.hidden.iter().map(|h| h.critical).sum();
    if hidden_critical > 0 {
        let n = hidden_critical.to_string();
        notes.push(
            L::new(
                "Critical problems hidden by the project's settings (lockpick.toml): {n}.",
                "Problemas críticos escondidos pelas configurações do projeto (lockpick.toml): {n}.",
            )
            .fill(&[("n", &n)]),
        );
    }
    if !r.skipped.is_empty() {
        let n = r.skipped.len().to_string();
        notes.push(
            L::new(
                "Files the scan could not read (check them by hand): {n}.",
                "Arquivos que a verificação não conseguiu ler (confira à mão): {n}.",
            )
            .fill(&[("n", &n)]),
        );
    }

    PublishCheck {
        ready: project && items.iter().all(|i| i.status != CheckStatus::Fail),
        items,
        notes,
    }
}
