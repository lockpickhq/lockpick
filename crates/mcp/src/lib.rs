// SPDX-License-Identifier: AGPL-3.0-only
//! # Lockpick for AI agents
//!
//! - [`serve_stdio`]: the MCP server behind `lockpick mcp`. Tools `scan`,
//!   `explain`, `fix_preview`, `fix_apply`, `verify` and `diff_since`, and the
//!   prompts `before-done` and `security-review`, over stdio only.
//! - [`hook`]: `lockpick hook install|uninstall|run`, the pre-commit hook
//!   that blocks a commit with a critical or high finding in staged files
//!   and prints a `<lockpick-fix>` block an agent can act on.
//!
//! The server works on one folder, chosen when it starts. It never reads or
//! writes outside it, never opens a socket, and writes only through the
//! engine's fix transaction, with the user's confirmation and the token of
//! the diff they saw.

pub mod agent;
mod git;
pub mod hook;
pub mod server;

pub use agent::Workspace;
pub use server::LockpickServer;

use anyhow::{Context, Result};
use lockpick_engine::Lang;
use rmcp::ServiceExt;
use std::path::Path;

/// Serves MCP over stdin/stdout for the project at `root` until the client
/// disconnects. Blocks; builds its own single-threaded runtime (engine work
/// runs on the blocking pool). Nothing but protocol messages goes to stdout.
pub fn serve_stdio(root: &Path, lang: Lang) -> Result<()> {
    let ws = Workspace::new(root, lang)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("could not start the MCP runtime")?;
    rt.block_on(async move {
        let service = LockpickServer::new(ws)
            .serve(rmcp::transport::stdio())
            .await
            .context("MCP handshake failed")?;
        service.waiting().await.context("MCP server stopped")?;
        Ok(())
    })
}
