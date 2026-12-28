<p align="center">
  <img src="assets/icon.png" width="112" height="112" alt="LinkHarbor icon" />
</p>

<h1 align="center">LinkHarbor</h1>

<p align="center">
  An <strong>AI-native</strong>, <strong>100% free</strong> macOS download manager powered by <strong>SwiftUI</strong> and a <strong>Rust</strong> turbo engine — built with native <strong>MCP</strong> support for Antigravity, Claude, Codex & Cursor.<br/>
  <strong>اولین دانلودر بومی مک با اتصال مستقیم به هوش مصنوعی (MCP)</strong> — کاملاً رایگان، پرسرعت با هسته <strong>Rust</strong> و رابط <strong>SwiftUI</strong>.
</p>

<p align="center">
  <a href="https://github.com/Mehrdadgame/Downloader/releases/latest">
    <img src="https://img.shields.io/github/v/release/Mehrdadgame/Downloader?label=macOS%20Latest&color=0D8F8C&style=for-the-badge" alt="Download Latest macOS Release" />
  </a>
  <a href="https://github.com/Mehrdadgame/Downloader/releases/tag/v1.2.2-win">
    <img src="https://img.shields.io/badge/Windows-v1.2.2--win%20(Tauri%20%2B%20WebView2)-0078D4?style=for-the-badge" alt="Download Windows Release" />
  </a>
  <img src="https://img.shields.io/badge/MCP-AI%20Agents%20Ready-7C3AED?style=for-the-badge" alt="MCP AI Agents Ready" />
  <img src="https://img.shields.io/badge/macOS-14.0%2B%20(Apple%20Silicon)-111827?style=for-the-badge" alt="macOS 14+" />
  <img src="https://img.shields.io/badge/License-MIT-2563EB?style=for-the-badge" alt="MIT License" />
</p>

---

<p align="center">
  <img src="assets/demo.gif" width="900" alt="LinkHarbor v1.2.2 demo: smart scanner, file-type chips, batch rename, parallel work-stealing downloads, multi-part grouping, and one-click AI MCP setup" />
</p>

<p align="center">
  <img src="assets/screenshot.png" width="900" alt="LinkHarbor v1.2.2 macOS main window with AI badge, multi-part grouping, and work-stealing segments" />
</p>

## Download Latest / دانلود آخرین نسخه

### macOS (Apple Silicon, macOS 14.0+)
- **Latest Release:** [Download `LinkHarbor-arm64.dmg` from Releases](https://github.com/Mehrdadgame/Downloader/releases/latest)
- Drag **LinkHarbor.app** into **Applications**.
- **First launch (macOS Gatekeeper):** Because this release is free and not notarized with a paid Apple Developer ID yet, **Right-Click → Open** on the first launch (or run `xattr -cr /Applications/LinkHarbor.app`).
- **No external dependencies:** `unar` (`LGPL-2.1`) is bundled inside `LinkHarbor.app/Contents/Helpers/unar` with App Sandbox inheritance — nothing extra to install!

### Windows (`x64`, Tauri v2 + WebView2)
- **Latest Windows Release:** [Download `.exe` / `.msi` from `v1.2.2-win`](https://github.com/Mehrdadgame/Downloader/releases/tag/v1.2.2-win) *(source branch: [`windows-tauri`](https://github.com/Mehrdadgame/Downloader/tree/windows-tauri))*
- **Recommended:** Run the `*_x64-setup.exe` installer (WebView2 is installed automatically if missing).
- **First launch (Windows SmartScreen):** Click **More info → Run anyway** on the first run because the build is unsigned.
- Includes bundled `linkharbor-mcp.exe` sidecar + one-click AI Connect Wizard for Antigravity, Codex CLI, Claude Desktop/Code, and Cursor.

---

## Features / امکانات
- **Smart Page Link Scanner** — Paste a webpage URL (supports `#fragment` sections like `#dlbox`), multiple direct URLs, raw HTML, `Index of /` directories, or multi-page pagination (`1–10` pages). Includes batch rename templates (`{index:02}-{name}.{ext}`) and thumbnail grid preview for images.
- **Toggleable File-Type Chips** — Turn extensions like `.RAR`, `.ZIP`, `.PDF`, `.MP4`, `.JPG` on or off with live counts and sizes so only your target files are downloaded.
- **Built-in Interactive Browser (`WKWebView`)** — Opens JS-rendered or authenticated download pages in a visible window, transfers session cookies/referer cleanly to the Rust engine, and extracts the rendered DOM or clicked downloads directly (never bypasses site protections).
- **Turbo Rust Download Engine** — HTTP/2 adaptive flow windows (`4 MB / 16 MB`), dynamic work-stealing chunk splitting (up to **10×16 connections**), `256 KB` write batching, HTTP/SOCKS5 proxy support, **Refresh Expired Link** (resume without losing downloaded bytes), persistent Pause/Resume, offline auto-pause (`NWPathMonitor`), scheduler + post-queue quit, and SHA-256 verification.
- **Multi-Part Grouping & Archive Extraction** — Collapses split archives (`.part01.rar`..`.part13.rar`, `.001`..`.00N`) into one card and auto-extracts from Part 1 only after every part completes. Extracts `.zip` (AES-256) and `.tar.gz` natively in Rust plus bundled `unar` (`LGPL-2.1`) for `.rar`/`.7z`. Detects password hints printed on the source page or saved list.
- **AI Agent Integration (MCP)** — First-launch **One-Click Connect Wizard** for **Antigravity**, **Claude Code / Desktop**, **Codex CLI**, and **Cursor** (non-destructive merge + `.bak` backup) via the bundled `linkharbor-mcp` stdio server (`Contents/Helpers/linkharbor-mcp`). Includes `download_and_wait`, `smart_scan_and_download`, `expected_sha256` verification, live `127.0.0.1` Bearer-token bridge (shows `AI` badge live in the app!), and manual copy configs in **Settings → AI / MCP**.
- **Browser Extension & Native macOS UX** — Includes a Manifest V3 extension (`browser-extension/`) using the `linkharbor://` URL scheme, Quick Look (`Space`), actionable notifications (`Open` / `Reveal` / `Extract`), GitHub Releases update checker, Homebrew cask template (`packaging/homebrew/linkharbor.rb`), and 5 languages (**English** default, **فارسی RTL**, **简体中文**, **Deutsch**, **Français**).

---

## Connect AI Agents (MCP) / اتصال به هوش مصنوعی

Let **Antigravity**, **Claude Code / Desktop**, **Codex CLI**, or **Cursor** scan pages, download files, verify `SHA-256`, and extract archives directly inside LinkHarbor. On first launch, a **One-Click Connect Wizard** lets you connect/disconnect any supported harness without editing JSON/TOML files manually (also accessible via **Settings → AI / MCP → One-Click Connect Wizard**). Full guide: [docs/AI_MCP.md](docs/AI_MCP.md).

<p align="center">
  <img src="assets/ai-wizard.png" width="840" alt="LinkHarbor One-Click AI Harness Connect Wizard for Antigravity, Codex CLI, Claude Desktop, Claude Code, and Cursor" />
</p>

```bash
# Claude Code (or just click Connect in the first-launch wizard)
claude mcp add linkharbor -- /Applications/LinkHarbor.app/Contents/Helpers/linkharbor-mcp
```

---

## Build from Source
```bash
git clone https://github.com/Mehrdadgame/Downloader.git
cd Downloader

# Run all Rust unit + integration tests
make test

# Build dist/LinkHarbor.app (macOS 14.0+ arm64)
make app

# Package DMG + ZIP + SHA-256 checksums
bash scripts/make_release.sh 1.2.2
```

> **Note:** New GitHub Releases are built and uploaded automatically via [.github/workflows/release.yml](.github/workflows/release.yml) whenever a tag matching `v*` (e.g. `v1.0.1`) is pushed.

---

## License
- LinkHarbor code is licensed under the [MIT License](LICENSE).
- Bundled `unar` helper (`Contents/Helpers/unar`) is licensed under **LGPL-2.1** — see [THIRD_PARTY_NOTICES.txt](macos-app/Resources/THIRD_PARTY_NOTICES.txt).
