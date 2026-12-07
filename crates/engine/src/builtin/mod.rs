// SPDX-License-Identifier: AGPL-3.0-only
//! Built-in analyzers: checks that need the whole project, not one file.

pub(crate) mod boundary;
mod config;
mod deps;
mod edge;
mod env;
pub use env::is_sensitive_name;
pub mod supabase;

use crate::model::Finding;
use crate::project::Project;
use crate::rule::CompiledRule;
use std::path::PathBuf;

pub struct Ctx<'a> {
    pub project: &'a Project,
    pub osv_paths: &'a [PathBuf],
    /// The full base `lockpick db update` installed, already verified.
    pub advisory_db: Option<&'a crate::osvdb::AdvisoryDb>,
}

pub fn run(name: &str, rule: &CompiledRule, ctx: &Ctx) -> Vec<Finding> {
    match name {
        "supabase-rls" => supabase::missing_rls(rule, ctx.project),
        "supabase-permissive-policy" => supabase::permissive_policies(rule, ctx.project),
        "supabase-insecure-view" => supabase::insecure_views(rule, ctx.project),
        "supabase-any-user-policy" => supabase::any_user_policies(rule, ctx.project),
        "supabase-anon-grant" => supabase::anon_grants(rule, ctx.project),
        "env-committed" => env::committed_env(rule, ctx.project),
        "public-dotfiles" => config::public_dotfiles(rule, ctx.project),
        "security-headers" => config::security_headers(rule, ctx.project),
        "osv-dependencies" => deps::vulnerable_dependencies(rule, ctx),
        "public-env-secret" => env::public_env_secrets(rule, ctx.project),
        "ai-key-in-browser" => env::ai_keys_in_browser(rule, ctx.project),
        "supabase-edge-admin" => edge::admin_without_caller_check(rule, ctx.project),
        "supabase-verify-jwt-off" => edge::verify_jwt_off(rule, ctx.project),
        "postgres-definer-search-path" => supabase::definer_without_search_path(rule, ctx.project),
        _ => Vec::new(),
    }
}

/// Counts shown in the report ("6 tables", "1,032 packages").
pub fn stats(project: &Project, rules: &[&CompiledRule]) -> crate::model::ScanStats {
    use crate::rule::CompiledDetector;
    let has = |f: fn(&CompiledDetector) -> bool| {
        rules.iter().filter(|r| r.detectors.iter().any(f)).count()
    };
    crate::model::ScanStats {
        sql_files: project
            .files
            .iter()
            .filter(|f| f.kind == crate::project::FileKind::Sql && !f.in_bundle)
            .count(),
        tables: supabase::replay(project).tables.len(),
        packages: deps::package_count(project),
        secret_rules: has(|d| matches!(d, CompiledDetector::Secret { .. })),
        code_rules: has(|d| !matches!(d, CompiledDetector::Secret { .. })),
    }
}
