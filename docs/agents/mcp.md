# MCP server

`lockpick mcp` serves the [Model Context Protocol](https://modelcontextprotocol.io)
over stdio for the project in the current folder (or `--root <folder>`).
Texts come in English by default; `--lang pt` switches rule texts to
Portuguese.

## Tools

| Tool | Writes? | What the agent gets |
|---|---|---|
| `scan` | no | Findings grouped by rule, worst first: severity, title, count, up to 5 locations with fingerprints, whether a verified fix exists, the score and a one-line next step |
| `explain` | no | For a `rule_id` or a finding `fingerprint`: why it is a hole, the attack, the manual fix, references; with a fingerprint also the file, line and masked snippet. `level`: `plain`, `dev` (default) or `audit` |
| `fix_preview` | no | The diff (secrets masked), findings per rule before and after a re-scan with the patch applied **in memory**, manual steps (rotate the key…), conflicts, and a `token` |
| `fix_apply` | **yes** | Writes exactly the previewed plan, atomically, with a backup. Needs `token` and `confirm: true` |
| `verify` | no | `ok: true` only when nothing at or above `fail_on` (default `high`) is left; otherwise what still blocks |
| `diff_since` | no | Findings that are new since a commit, branch or tag (`ref`), compared by stable fingerprint, and how many were fixed |

Prompts: `before-done` (run `verify`, fix, repeat until ok) and
`security-review` (scan, explain in plain words, propose fixes, write
nothing without approval).

A typical session: `scan` → `explain` → `fix_preview` → *you approve the
diff* → `fix_apply` → `verify`.

## Claude Code

```sh
# this project only (writes .mcp.json, which you can commit)
claude mcp add --scope project lockpick -- lockpick mcp
```

or by hand, in `.mcp.json` at the project root:

```json
{
  "mcpServers": {
    "lockpick": { "command": "lockpick", "args": ["mcp"] }
  }
}
```

Claude Code starts the server in the project folder. To let the read-only
tools run without a prompt, allow them in `.claude/settings.json` and leave
`fix_apply` out, so you approve every write:

```json
{
  "permissions": {
    "allow": [
      "mcp__lockpick__scan",
      "mcp__lockpick__explain",
      "mcp__lockpick__fix_preview",
      "mcp__lockpick__verify",
      "mcp__lockpick__diff_since"
    ]
  }
}
```

## Cursor

`.cursor/mcp.json` in the project:

```json
{
  "mcpServers": {
    "lockpick": {
      "command": "lockpick",
      "args": ["mcp", "--root", "${workspaceFolder}"]
    }
  }
}
```

Keep "Auto-run" off for `fix_apply` (Settings › Features › MCP), so Cursor
asks before it writes.

## Windsurf

`~/.codeium/windsurf/mcp_config.json` (Windsurf starts servers outside the
project, so pass the folder):

```json
{
  "mcpServers": {
    "lockpick": {
      "command": "lockpick",
      "args": ["mcp", "--root", "/path/to/your/app"]
    }
  }
}
```

## Other clients

Any MCP client that speaks stdio works: the command is `lockpick mcp`, with
`--root <folder>` when the client does not start servers in the project.

## Errors the agent sees

Tool errors come back as `{"error": "…"}` with `isError: true` and say what
to do next, for example:

- `not written: confirm must be true, and only after the user approved the previewed diff`
- `unknown token: call fix_preview first and pass the token it returns`
- `the files changed since the preview, so this token no longer matches; call fix_preview again and show the new diff`
- `path "../x" must be a folder inside the project`
