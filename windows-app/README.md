# LinkHarbor for Windows (`Tauri v2` + `WebView2` + `Rust`)

This branch (`windows-tauri`) adds a native Windows build of **LinkHarbor** powered by **Tauri v2**, **Microsoft Edge WebView2**, and the shared **`rust-core`** turbo download engine.

## Features
- **Zero-copy shared Rust core (`rust-core`)** — Uses `linkharbor-core` directly as a Rust crate (`rlib`) with HTTP/2 adaptive windows (`4 MB / 16 MB`), work-stealing `10×16` parallel connections, HTTP/SOCKS5 proxy, Refresh Expired Link, persistent Pause/Resume, and SHA-256 verification.
- **Native WebView2 UI (`windows-app/ui/`)** — Lightweight zero-build HTML/CSS/JS frontend with Dark/Light/System modes, 5 accent themes, and **5 languages** (`English`, `فارسی RTL`, `简体中文`, `Deutsch`, `Français`).
- **One-Click AI Harness Connect Wizard (MCP)** — Automatically connects/disconnects **Antigravity** (`%USERPROFILE%\.gemini\config\mcp_config.json`), **Codex CLI** (`%USERPROFILE%\.codex\config.toml`), **Claude Desktop** (`%APPDATA%\Claude\claude_desktop_config.json`), **Claude Code** (`%USERPROFILE%\.claude.json`), and **Cursor** (`%USERPROFILE%\.cursor\mcp.json`) with automatic `.bak` backups.
- **Built-in WebView2 Browser** — Opens JS-rendered or authenticated pages directly in a child WebView2 window.
- **Archive Extraction** — Pure-Rust `zip` (AES-256) / `tar.gz` plus auto-detection of `7-Zip` (`7z.exe`), `unar.exe`, `UnRAR.exe`, and Windows `tar.exe` (with `CREATE_NO_WINDOW` so no black console flashes!).
- **Automatic Windows Installers** — GitHub Actions (`.github/workflows/windows-release.yml`) builds both **NSIS (`.exe`)** and **MSI** installers with automatic WebView2 bootstrapper on `windows-latest`.

## Build Locally on Windows
Requirements:
- Windows 10/11 (`x64`)
- Visual Studio Build Tools 2022 (`Desktop development with C++`)
- Rust (`x86_64-pc-windows-msvc`)
- `cargo install tauri-cli --version "^2" --locked`

```powershell
# 1. Run core tests
cargo test --manifest-path rust-core/Cargo.toml

# 2. Build MCP sidecar binary and place it for Tauri bundling
cargo build --release --manifest-path rust-core/Cargo.toml --bin linkharbor-mcp
mkdir windows-app\src-tauri\binaries -Force
copy rust-core\target\release\linkharbor-mcp.exe windows-app\src-tauri\binaries\linkharbor-mcp-x86_64-pc-windows-msvc.exe

# 3. Build NSIS .exe + MSI installers
cd windows-app
cargo tauri build
```

## Notes
- Because this branch was authored on macOS, the final MSVC `.exe`/`.msi` installer is compiled by `.github/workflows/windows-release.yml` on GitHub's `windows-latest` runner.
- Code is MIT-licensed.
