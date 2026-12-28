# Connecting AI Agents (MCP) to LinkHarbor

LinkHarbor ships a standalone **Model Context Protocol (MCP)** `stdio` server at:
```text
/Applications/LinkHarbor.app/Contents/Helpers/linkharbor-mcp
```
*(Or in your build folder: `dist/LinkHarbor.app/Contents/Helpers/linkharbor-mcp`)*

When **LinkHarbor.app** is running, tool calls are forwarded live over `127.0.0.1` (authenticated with a random 256-bit Bearer token written with `0600` permissions to `mcp_bridge.json`) so downloads appear immediately in the macOS UI with an **AI** badge. When the app is closed, `linkharbor-mcp` runs standalone using the same Rust engine.

## One-Click Setup Wizard (Recommended)

On first launch, **LinkHarbor** opens the **AI Harness Connect Wizard** automatically (also available anytime via **Settings → AI / MCP → One-Click Connect Wizard**). Click **Connect** next to **Antigravity**, **Claude Desktop**, **Claude Code**, **Cursor**, or **Codex CLI**:
- Safely merges the `linkharbor` entry without overwriting your existing MCP servers.
- Creates a `.bak` backup alongside existing config files (when folder access is granted).
- Because LinkHarbor is App Sandboxed, macOS displays a single native folder/file consent dialog pointed directly at the config folder — click **Grant & Connect** once to finish.

## Manual Setup

### Claude Code
```bash
claude mcp add linkharbor -- /Applications/LinkHarbor.app/Contents/Helpers/linkharbor-mcp
```

### Antigravity / Claude Desktop / Cursor (`mcp_config.json`)
```json
{
  "mcpServers": {
    "linkharbor": {
      "command": "/Applications/LinkHarbor.app/Contents/Helpers/linkharbor-mcp",
      "args": []
    }
  }
}
```

### Codex CLI (`~/.codex/config.toml`)
```toml
[mcp_servers.linkharbor]
command = "/Applications/LinkHarbor.app/Contents/Helpers/linkharbor-mcp"
args = []
```

## Available Tools
- `download_and_wait` — Download a file, wait for completion (saves polling tokens), verify `expected_sha256`, and optionally extract archives.
- `smart_scan_and_download` — Scan 1–10 pages, filter by `extensions` or `regex_filter`, preview (`dry_run: true`) or enqueue everything in one call.
- `scan_page` / `probe_links` — Inspect pages, `Index of /` directories, sizes, and printed password hints.
- `enqueue_downloads` / `list_downloads` / `control_download` (incl. `refresh_url`)
- `extract_archive` / `verify_sha256`

## Security
- Strictly local loopback (`127.0.0.1`) with constant-time Bearer token verification.
- Blocks writes to sensitive system paths (`/etc`, `/System`, `/Library`, `/usr`, `/bin`, `/sbin`, `/var`) and hidden home dirs (`~/.ssh`, `~/.gnupg`, `~/.aws`, `~/.config`).
- Rejects `..` path traversal.
