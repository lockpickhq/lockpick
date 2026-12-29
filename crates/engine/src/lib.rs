// SPDX-License-Identifier: AGPL-3.0-only
//! # Lockpick engine
//!
//! One engine for the CLI, the desktop app, CI and the cloud: it scans a
//! project folder **locally** for the security holes AI-built apps ship with
//! (leaked keys, Supabase tables without RLS, open Firebase rules, unverified
//! Stripe webhooks, ...), shows the proof, and suggests verified fixes.
//!
//! ```no_run
//! let report = lockpick_engine::scan(std::path::Path::new("."), &Default::default()).unwrap();
//! for f in &report.findings {
//!     println!("{} {}:{}", f.rule_id, f.file, f.line);
//! }
//! ```

pub mod attack_path;
mod builtin;
pub mod cache;
pub mod fix;
mod gitindex;
pub mod i18n;
mod incremental;
pub mod lang;
pub mod model;
pub mod osvdb;
pub mod output;
pub mod project;
pub mod publish;
pub mod rule;
mod rule_spec;
pub mod safe_fs;
pub mod scan;
pub mod secrets;
#[doc(hidden)]
pub mod testing;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

pub use i18n::{Lang, L};
pub use model::{
    AdvisoryDbInfo, Confidence, DbSource, Finding, Hidden, HiddenKind, Notice, Report, Severity,
    SnippetLine,
};
pub use rule::{builtin_rules, CompiledRule, Rule, RuleSet};
pub use scan::{
    scan, scan_with, scan_with_control, scan_with_progress, Cancelled, Progress, ScanControl,
    ScanOptions,
};

/// Engine version, shown in reports.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Number of advisories in the bundled offline OSV snapshot.
pub fn bundled_advisories() -> usize {
    osvdb::bundled_db().len()
}
