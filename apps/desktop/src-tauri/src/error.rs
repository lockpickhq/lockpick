// SPDX-License-Identifier: AGPL-3.0-only
//! Errors as the page sees them: a message in both languages, a code the
//! screens pick their state from (ADR 0002, section 2), and the technical
//! text apart, as copyable details (S8, 0.5).
//!
//! No English-only text reaches a user who reads Portuguese: an error made
//! with [`localized`] carries both languages; any other one (an engine
//! message, a `bail!` of this crate, what the system said) is looked up in
//! [`KNOWN`], else gets the plain sentence of its code, and its own words go
//! to `detail`. A test reads every `bail!` and `anyhow!` of this crate and
//! fails on one that is neither in [`KNOWN`] nor in [`INTERNAL`].

use lockpick_engine::L;
use serde::Serialize;
use std::fmt;
use std::io::ErrorKind;

/// What went wrong, for the page to choose a state without reading text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Code {
    Cancelled,
    NotFound,
    NotAFolder,
    Permission,
    NotAuthorized,
    NotUtf8,
    StalePlan,
    Conflict,
    EditedSince,
    PendingTx,
    NoAutofix,
    NetworkOff,
    /// The feature is on, but the connection failed.
    Offline,
    /// No system keychain to keep a token in (DK4): it is never written to a file.
    Keychain,
    /// GitHub refused the token, or it expired: connect again (DK4).
    GithubAuth,
    /// The user stopped connecting GitHub (S8: not "scan cancelled").
    ConnectCancelled,
    Other,
}

impl Code {
    /// Every code, for the test that each one has a state and text in the
    /// page (`src/lib/edge.ts`).
    #[cfg(test)]
    pub const ALL: &'static [Code] = &[
        Code::Cancelled,
        Code::NotFound,
        Code::NotAFolder,
        Code::Permission,
        Code::NotAuthorized,
        Code::NotUtf8,
        Code::StalePlan,
        Code::Conflict,
        Code::EditedSince,
        Code::PendingTx,
        Code::NoAutofix,
        Code::NetworkOff,
        Code::Offline,
        Code::Keychain,
        Code::GithubAuth,
        Code::ConnectCancelled,
        Code::Other,
    ];
}

/// An error with a message in both languages, shown as is to the user.
#[derive(Debug)]
pub struct Localized {
    pub text: L,
    pub code: Code,
}

impl fmt::Display for Localized {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text.en)
    }
}

impl std::error::Error for Localized {}

pub fn localized(code: Code, en: impl Into<String>, pt: impl Into<String>) -> anyhow::Error {
    Localized {
        text: L::new(en, pt),
        code,
    }
    .into()
}

pub fn network_off() -> anyhow::Error {
    localized(
        Code::NetworkOff,
        "This feature is off in Settings > Privacy, so it does not connect.",
        "Este recurso está desligado em Configurações > Privacidade, então não conecta.",
    )
}

/// The user stopped connecting GitHub (DK4).
pub fn cancelled_connect() -> anyhow::Error {
    localized(
        Code::ConnectCancelled,
        "Connection cancelled.",
        "Conexão cancelada.",
    )
}

pub fn cancelled() -> anyhow::Error {
    localized(Code::Cancelled, "Scan cancelled.", "Varredura cancelada.")
}

/// Errors reach the screen in the user's language.
#[derive(Clone, Debug, Serialize)]
pub struct AppError {
    pub en: String,
    pub pt: String,
    pub code: Code,
    /// The technical text (engine, system, this crate), untranslated, for
    /// "details" and "copy". `None` when the message says it all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Messages that are not [`Localized`] but reach a screen: a piece of the
/// text, its code, and what the user reads. The first match wins.
const KNOWN: &[(&str, Code, &str, &str)] = &[
    // Engine: the fix transaction (crates/engine/src/fix).
    (
        // S1: the keychain was away when the app started; it is asked once
        // per run, so the way back is a new start.
        "the key that sealed the fix journal is not available",
        Code::Keychain,
        "An interrupted fix was saved with the key in the system keychain, which is not available now. Unlock the keychain and open Lockpick again to recover it.",
        "Uma correção interrompida foi guardada com a chave do chaveiro do sistema, que não está disponível agora. Desbloqueie o chaveiro e abra o Lockpick de novo para recuperá-la.",
    ),
    (
        "changed since the fix was planned",
        Code::StalePlan,
        "A file changed since the fix was planned. Review the fix again.",
        "Um arquivo mudou desde que a correção foi planejada. Revise a correção de novo.",
    ),
    (
        "changed since it was reviewed",
        Code::StalePlan,
        "The fix changed since you reviewed it. Review it again.",
        "A correção mudou desde que você revisou. Revise de novo.",
    ),
    (
        "is not UTF-8 text",
        Code::NotUtf8,
        "A file of this fix is not UTF-8 text, so Lockpick will not rewrite it. Fix it by hand.",
        "Um arquivo desta correção não é texto UTF-8, então o Lockpick não o reescreve. Corrija à mão.",
    ),
    (
        "change the same lines",
        Code::Conflict,
        "Two fixes change the same lines. Fix one rule at a time.",
        "Duas correções mudam as mesmas linhas. Corrija uma regra de cada vez.",
    ),
    (
        "a fix was interrupted in this project",
        Code::PendingTx,
        "A fix was interrupted in this project. Recover it before fixing again.",
        "Uma correção foi interrompida neste projeto. Recupere antes de corrigir de novo.",
    ),
    (
        "the interrupted fix changed since it was shown",
        Code::PendingTx,
        "The interrupted fix changed since it was shown. Look at it again before recovering.",
        "A correção interrompida mudou desde que foi mostrada. Veja de novo antes de recuperar.",
    ),
    (
        "every file was put back",
        Code::Other,
        "The fix could not be written, and every file was put back as it was.",
        "A correção não pôde ser gravada, e todos os arquivos voltaram a ser como eram.",
    ),
    (
        "nothing was changed",
        Code::Other,
        "The fix could not be prepared; nothing was changed.",
        "A correção não pôde ser preparada; nada foi mudado.",
    ),
    (
        "could not be put back yet",
        Code::PendingTx,
        "The fix failed halfway and some files could not be put back yet. Recover the interrupted fix to put them back.",
        "A correção falhou no meio e alguns arquivos ainda não voltaram. Recupere a correção interrompida para restaurá-los.",
    ),
    (
        "fix journal",
        Code::Other,
        "Lockpick could not keep the record of this fix, so nothing was written.",
        "O Lockpick não conseguiu guardar o registro desta correção, então nada foi gravado.",
    ),
    (
        "refusing",
        Code::Other,
        "Lockpick refused to write there: the path leaves the project or goes through a link.",
        "O Lockpick se recusou a gravar ali: o caminho sai do projeto ou passa por um atalho.",
    ),
    // This crate.
    (
        "too many rules",
        Code::Other,
        "Too many rules in one fix.",
        "Regras demais numa só correção.",
    ),
    (
        "unknown rule",
        Code::NoAutofix,
        "Lockpick does not know this rule, or it has no automatic fix.",
        "O Lockpick não conhece esta regra, ou ela não tem correção automática.",
    ),
    (
        "unknown finding",
        Code::StalePlan,
        "This problem is no longer in the report. Scan again.",
        "Este problema não está mais no laudo. Verifique de novo.",
    ),
    (
        "unknown provider",
        Code::Other,
        "Lockpick does not know this provider.",
        "O Lockpick não conhece este provedor.",
    ),
    (
        "keep backups between",
        Code::Other,
        "Keep backups between 1 and 365 days.",
        "Guarde as cópias entre 1 e 365 dias.",
    ),
    (
        "backup",
        Code::Other,
        "This backup cannot be opened here: it is missing, damaged, or sealed with a key this computer does not have.",
        "Esta cópia de segurança não abre aqui: ela sumiu, está danificada, ou foi selada com uma chave que este computador não tem.",
    ),
    (
        "scans per project",
        Code::Other,
        "Keep between 10 and 10,000 checks per project.",
        "Guarde entre 10 e 10.000 verificações por projeto.",
    ),
    (
        "keychain",
        Code::Keychain,
        "The system keychain is not available.",
        "O chaveiro do sistema não está disponível.",
    ),
    (
        "no update to install",
        Code::Other,
        "There is no update to install. Check for updates first.",
        "Não há atualização para instalar. Procure atualizações primeiro.",
    ),
    (
        "not a downloaded repository",
        Code::NotAuthorized,
        "This folder is not a repository downloaded from GitHub.",
        "Esta pasta não é um repositório baixado do GitHub.",
    ),
    (
        "not a repository name",
        Code::NotFound,
        "That is not the name of a GitHub repository (owner/name).",
        "Isso não é o nome de um repositório do GitHub (dono/nome).",
    ),
    (
        "GitHub answered",
        Code::Offline,
        "GitHub answered in a way Lockpick did not expect. Try again in a moment.",
        "O GitHub respondeu de um jeito que o Lockpick não esperava. Tente de novo daqui a pouco.",
    ),
    (
        "no connection in progress",
        Code::ConnectCancelled,
        "There is no GitHub connection in progress. Start again.",
        "Não há conexão com o GitHub em andamento. Comece de novo.",
    ),
];

/// `bail!`/`anyhow!` texts of this crate that never need their own words:
/// programming errors and refused hostile input. They reach the page with
/// the plain sentence of their code, and the text as details.
#[cfg(test)]
const INTERNAL: &[&str] = &[
    "not an https URL",
    "x",
    "{e}",
    "not a pull request",
    "unknown page",
    "{url} is outside GitHub's hosts",
    "unknown format {other}",
    "no commit",
    "no pull request number",
    "no tree",
    "the commit has no tree",
    "the branch has no commit",
    "the repository has no default branch",
    "an unusual branch name",
    "{} is not a plain folder",
    "invalid id",
    "bad public key: {e}",
    "the update file points outside the allowed hosts",
    "encrypting failed",
    "Secret Service is not running",
    "not a sealed file",
    "the sealed file is cut short",
];

/// The plain sentence of a code, for a message Lockpick has no words of its
/// own for.
fn generic(code: Code) -> (&'static str, &'static str) {
    match code {
        Code::NotFound => (
            "Lockpick could not find a file or folder it needs.",
            "O Lockpick não encontrou um arquivo ou pasta de que precisa.",
        ),
        Code::Permission => (
            "The system did not let Lockpick open a file or folder.",
            "O sistema não deixou o Lockpick abrir um arquivo ou pasta.",
        ),
        _ => (
            "Something went wrong. The details below say what.",
            "Algo deu errado. Os detalhes abaixo dizem o quê.",
        ),
    }
}

/// The code of an error that did not come with one: what the system said.
fn code_of(e: &anyhow::Error) -> Code {
    for cause in e.chain() {
        if let Some(io) = cause.downcast_ref::<std::io::Error>() {
            return match io.kind() {
                ErrorKind::NotFound => Code::NotFound,
                ErrorKind::PermissionDenied => Code::Permission,
                _ => Code::Other,
            };
        }
    }
    Code::Other
}

impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        if let Some(l) = e.downcast_ref::<Localized>() {
            return AppError {
                en: l.text.en.clone(),
                pt: l.text.pt.clone(),
                code: l.code,
                detail: None,
            };
        }
        let text = format!("{e:#}");
        let io = code_of(&e);
        let (code, en, pt) = match KNOWN.iter().find(|(needle, ..)| text.contains(needle)) {
            // What the system said (permission, missing file) is the better
            // code when there is one.
            Some((_, code, en, pt)) => (if io == Code::Other { *code } else { io }, *en, *pt),
            None => {
                let (en, pt) = generic(io);
                (io, en, pt)
            }
        };
        AppError {
            en: en.to_string(),
            pt: pt.to_string(),
            code,
            detail: Some(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_serialize_as_the_adr_says() {
        let v = serde_json::to_value(AppError::from(localized(Code::StalePlan, "a", "b"))).unwrap();
        assert_eq!(v["code"], "stale-plan");
        assert!(v.get("detail").is_none());
        let io = anyhow::Error::from(std::io::Error::from(ErrorKind::PermissionDenied));
        assert_eq!(
            AppError::from(io.context("reading x")).code,
            Code::Permission
        );
        assert_eq!(AppError::from(anyhow::anyhow!("x")).code, Code::Other);
        let v = serde_json::to_value(AppError::from(cancelled_connect())).unwrap();
        assert_eq!(v["code"], "connect-cancelled");
    }

    /// S8: an English-only message never reaches the page as the message;
    /// it goes to the details.
    #[test]
    fn untranslated_text_goes_to_the_details() {
        let e = AppError::from(anyhow::anyhow!(
            "src/app.ts changed since the fix was planned; run it again"
        ));
        assert_eq!(e.code, Code::StalePlan);
        assert!(e.pt.starts_with("Um arquivo mudou"), "{}", e.pt);
        assert!(e.detail.as_deref().unwrap().contains("src/app.ts"));
        // A journal waiting for the keychain says how to get it back.
        let e = AppError::from(anyhow::Error::new(lockpick_engine::fix::KeyUnavailable(
            "locked".into(),
        )));
        assert_eq!(e.code, Code::Keychain);
        assert!(e.pt.contains("Desbloqueie o chaveiro"), "{}", e.pt);
        let e = AppError::from(anyhow::anyhow!("database exploded"));
        assert_eq!(e.code, Code::Other);
        assert_ne!(e.en, e.pt);
        assert_eq!(e.detail.as_deref(), Some("database exploded"));
        for (needle, _, en, pt) in KNOWN {
            assert!(!needle.is_empty());
            assert_ne!(en, pt, "{needle}");
        }
    }

    /// S8: every code Rust sends has its own state in the page (edge.ts)
    /// and a title and text in both languages.
    #[test]
    fn every_code_has_a_state_and_text_in_the_page() {
        let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/lib");
        let edge = std::fs::read_to_string(page.join("edge.ts")).unwrap();
        let known = edge
            .split("const KNOWN = [")
            .nth(1)
            .and_then(|s| s.split("] as const").next())
            .unwrap();
        for lang in ["pt", "en"] {
            let text = std::fs::read_to_string(page.join(format!("i18n/{lang}.ts"))).unwrap();
            for code in Code::ALL {
                let id = serde_json::to_value(code).unwrap();
                let id = id.as_str().unwrap();
                if id != "other" {
                    assert!(
                        known.contains(&format!("\"{id}\"")),
                        "{id} has no state in edge.ts"
                    );
                }
                for part in ["title", "body"] {
                    assert!(
                        text.contains(&format!("\"err.{id}.{part}\"")),
                        "{lang}: err.{id}.{part} missing"
                    );
                }
            }
        }
    }

    /// The text inside `bail!("...")`, `anyhow!("...")` and
    /// `anyhow::anyhow!("...")` in `src`.
    fn literals(src: &str) -> Vec<String> {
        let mut out = Vec::new();
        for start in ["bail!(\"", "anyhow!(\""] {
            let mut rest = src;
            while let Some(i) = rest.find(start) {
                rest = &rest[i + start.len()..];
                let end = rest.find('"').unwrap_or(rest.len());
                out.push(rest[..end].to_string());
            }
        }
        out
    }

    /// S8: every `bail!`/`anyhow!` a command can reach is translated
    /// ([`KNOWN`]) or knowingly left to the generic sentence ([`INTERNAL`]).
    /// A new one fails here until it is one or the other.
    #[test]
    fn every_error_message_is_translated_or_internal() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![dir];
        let mut missing = Vec::new();
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") || p.ends_with("error.rs") {
                    continue;
                }
                let src = std::fs::read_to_string(&p).unwrap();
                // Messages inside the files' tests never reach a command.
                let src = src.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
                for m in literals(src) {
                    let translated = KNOWN.iter().any(|(needle, ..)| m.contains(needle));
                    if !translated && !INTERNAL.contains(&m.as_str()) {
                        missing.push(format!("{}: {m}", p.display()));
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "untranslated error messages (add them to KNOWN or INTERNAL):\n{}",
            missing.join("\n")
        );
    }
}
