<p align="center">
  <img src="assets/icon.png" width="112" height="112" alt="LinkHarbor icon" />
</p>

<h1 align="center">LinkHarbor</h1>

<p align="center">
  An <strong>AI-native</strong>, <strong>100% free</strong> macOS &amp; Windows download manager powered by <strong>Rust</strong> (up to <strong>32×</strong> connections) — with one-click <strong>MCP</strong> setup, Hugging Face models, BitTorrent/Magnet, video/audio (<code>yt-dlp</code>), and smart archive extraction.<br/>
  <strong>دانلودر بومی AI-native برای مک و ویندوز با اتصال تک‌کلیکی MCP</strong> — کاملاً رایگان، تا ۳۲ اتصال هم‌زمان، Hugging Face، تورنت و اکسترکت هوشمند آرشیو.
</p>

<p align="center">
  <a href="https://mehrdadgame.github.io/Downloader/">
    <img src="https://img.shields.io/badge/Website-GitHub%20Pages-0D9488?style=for-the-badge" alt="LinkHarbor Website" />
  </a>
  <a href="https://github.com/Mehrdadgame/Downloader/releases/latest">
    <img src="https://img.shields.io/github/v/release/Mehrdadgame/Downloader?label=Download%20Latest&color=0D8F8C&style=for-the-badge" alt="Download Latest Release (macOS & Windows)" />
  </a>
  <img src="https://img.shields.io/badge/macOS%20%2B%20Windows-Apple%20Silicon%20%7C%20x64-111827?style=for-the-badge" alt="macOS and Windows" />
  <img src="https://img.shields.io/badge/MCP-AI%20Agents%20Ready-7C3AED?style=for-the-badge" alt="MCP AI Agents Ready" />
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

Every release bundles both **macOS** and **Windows** installers in one place: **[GitHub Releases (Latest)](https://github.com/Mehrdadgame/Downloader/releases/latest)**.

### macOS (Apple Silicon, macOS 14.0+)
- Download `LinkHarbor-v*-arm64.dmg` (or `.zip`) and drag **LinkHarbor.app** into **Applications**.
- **First launch (macOS 15+ Gatekeeper):** Because this release is free and not notarized with a paid Apple Developer ID yet, macOS removes the old `Right-Click → Open` bypass. Double-click once → click **Done** → open **System Settings → Privacy & Security** → scroll down and click **Open Anyway** (one-time only). Alternatively, run `xattr -cr /Applications/LinkHarbor.app`.
- **No external dependencies:** `unar` (`LGPL-2.1`) and `linkharbor-mcp` are bundled inside the app.

### Windows (`x64`, Tauri v2 + WebView2)
- Download `LinkHarbor_*_x64-setup.exe` (recommended) or `LinkHarbor_*_x64_en-US.msi` from the **same latest release**.
- **First launch (Windows SmartScreen):** Click **More info → Run anyway** (unsigned build). WebView2 installs automatically if missing.
- Includes bundled `linkharbor-mcp.exe` sidecar + one-click AI Connect Wizard for Antigravity, Codex CLI, Claude Desktop/Code, and Cursor. *(Build guide: [windows-app/README.md](windows-app/README.md))*

---

## Features / امکانات
- **Smart Page Link Scanner** — Paste a webpage URL (supports `#fragment` sections like `#dlbox`), multiple direct URLs, raw HTML, `Index of /` directories, or multi-page pagination (`1–10` pages). Includes batch rename templates (`{index:02}-{name}.{ext}`) and thumbnail grid preview for images.
- **Toggleable File-Type Chips** — Turn extensions like `.RAR`, `.ZIP`, `.PDF`, `.MP4`, `.JPG` on or off with live counts and sizes so only your target files are downloaded.
- **Built-in Interactive Browser (`WKWebView`)** — Opens JS-rendered or authenticated download pages in a visible window, transfers session cookies/referer cleanly to the Rust engine, and extracts the rendered DOM or clicked downloads directly (never bypasses site protections).
- **Turbo Rust Download Engine** — HTTP/2 adaptive flow windows (`4 MB / 16 MB`), dynamic work-stealing chunk splitting (up to **10×32 connections**), `256 KB` write batching, crash-safe **`ETag` / `Last-Modified` / `Content-Length`** resume validation, HTTP/SOCKS5 proxy support, **Refresh Expired Link** (resume without losing downloaded bytes), persistent Pause/Resume, offline auto-pause (`NWPathMonitor`), scheduler + post-queue quit, and SHA-256 verification.
- **Hugging Face AI Model Downloader** — Paste a repo ID (`Qwen/Qwen3-8B`) or URL, pick GGUF/Safetensors files with quant labels, optional mirrors (`hf-mirror.com`) & gated HF tokens, and automatic LFS **`SHA-256`** verification.
- **BitTorrent & Magnet Support** — Pure-Rust bencode & SHA-1 `info_hash` parser with file list/tracker inspection and live `aria2c` downloading (`brew install aria2` / `winget install aria2.aria2`, zero-seed mode).
- **Video & Audio Downloader (`yt-dlp`)** — Probe qualities and download MP4 or MP3 from 1,800+ sites safely via `yt-dlp` + `ffmpeg` (zero shell injection).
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
