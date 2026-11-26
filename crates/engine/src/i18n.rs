// SPDX-License-Identifier: AGPL-3.0-only
//! Two-language text (English and Brazilian Portuguese).

use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    Pt,
}

impl FromStr for Lang {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.to_ascii_lowercase();
        if s.starts_with("pt") {
            Ok(Lang::Pt)
        } else if s.starts_with("en") {
            Ok(Lang::En)
        } else {
            Err(format!("unknown language {s:?} (use \"en\" or \"pt\")"))
        }
    }
}

impl fmt::Display for Lang {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Lang::En => "en",
            Lang::Pt => "pt",
        })
    }
}

/// A piece of text in both supported languages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct L {
    pub en: String,
    pub pt: String,
}

impl L {
    pub fn new(en: impl Into<String>, pt: impl Into<String>) -> Self {
        L {
            en: en.into(),
            pt: pt.into(),
        }
    }

    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => &self.en,
            Lang::Pt => &self.pt,
        }
    }

    /// Replaces `{key}` placeholders in both languages.
    pub fn fill(&self, vars: &[(&str, &str)]) -> L {
        let apply = |s: &str| {
            let mut s = s.to_string();
            for (k, v) in vars {
                s = s.replace(&format!("{{{k}}}"), v);
            }
            s
        };
        L {
            en: apply(&self.en),
            pt: apply(&self.pt),
        }
    }
}
