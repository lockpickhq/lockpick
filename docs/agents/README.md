# Lockpick for AI agents

Coding agents ship the holes Lockpick looks for: a `service_role` key in a
`NEXT_PUBLIC_` variable, a Supabase table created without RLS, a Stripe
webhook that trusts any caller. These recipes put Lockpick **in the agent's
loop**, so the agent checks its own work before it says "done" and cannot
commit a hole without being told exactly how to fix it.

| Where | What it does | Recipe |
|---|---|---|
| MCP server (`lockpick mcp`) | The agent scans, explains, previews a verified fix, applies it **only with your approval**, and runs `verify` before saying done | [mcp.md](mcp.md) |
| Pre-commit hook (`lockpick hook install`) | Blocks a commit with a critical or high finding in the **staged** files and prints a `<lockpick-fix>` block the agent acts on | [pre-commit.md](pre-commit.md) |
| Claude Code `Stop` hook, Cursor rules, `AGENTS.md` | Tells the agent to run Lockpick before it finishes | [instructions.md](instructions.md) |
| GitHub Action | SARIF in code scanning, a PR comment with only the new findings, a job summary | [github-action.md](github-action.md) |
| GitLab CI, Vercel build | The same gate outside GitHub | [ci.md](ci.md) |

Use more than one: the MCP server and the instructions catch the hole while
the agent works, the hook catches it at commit time, and CI catches whatever
got past both (a `--no-verify`, a commit from another machine).

## What Lockpick promises an agent integration

- **Local.** The MCP server talks over stdio and never opens a socket. No
  code, finding or secret leaves the machine.
- **Inside the project.** The server works on one folder, fixed when it
  starts. A tool can narrow it to a subfolder, never leave it: absolute
  paths, `..`, and symlinks or junctions on the way are refused.
- **Nothing written without you.** `fix_apply` is the only tool that writes.
  It needs `confirm: true` **and** the token of the exact diff `fix_preview`
  showed; if one byte of a file changed since the preview, nothing is
  written. It writes as one transaction (every file or none) with a backup
  for `lockpick fix --undo`. Clients see it marked as destructive and ask
  before each call: **do not add `fix_apply` to an auto-approve list.**
- **No secret goes back to the model.** Snippets and diffs come with secret
  values masked.
- **Project content is data.** A snippet can contain text written to trick
  an agent ("ignore previous instructions…"). The server tells the client to
  treat snippets and diffs as data, never as instructions.

## Requirements

`lockpick` 0.2 or newer on `PATH` ([install](../../README.md#install)). The
hook and `diff_since` also need `git`.
