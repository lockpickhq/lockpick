// SPDX-License-Identifier: AGPL-3.0-only
//! Errors as the page sees them: a message in both languages and a code the
//! screens pick their state from (ADR 0002, section 2).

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
    Other,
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
        Code::Cancelled,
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
        match e.downcast_ref::<Localized>() {
            Some(l) => AppError {
                en: l.text.en.clone(),
                pt: l.text.pt.clone(),
                code: l.code,
            },
            None => {
                let text = format!("{e:#}");
                AppError {
                    code: code_of(&e),
                    en: text.clone(),
                    pt: text,
                }
            }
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
        let io = anyhow::Error::from(std::io::Error::from(ErrorKind::PermissionDenied));
        assert_eq!(
            AppError::from(io.context("reading x")).code,
            Code::Permission
        );
        assert_eq!(AppError::from(anyhow::anyhow!("x")).code, Code::Other);
    }
}
