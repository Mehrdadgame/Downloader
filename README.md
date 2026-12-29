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
  <img src="assets/demo.gif" width="900" alt="LinkHarbor demo: smart scanner, file-type chips, batch rename, parallel work-stealing downloads, multi-part grouping, and one-click AI MCP setup" />
</p>

<p align="center">
  <img src="assets/screenshot.png" width="900" alt="LinkHarbor macOS main window with AI badge, multi-part grouping, and work-stealing segments" />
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
- **Turbo Rust Download Engine** — HTTP/2 adaptive flow windows (`4 MB / 16 MB`), dynamic work-stealing chunk splitting (up to **10×32 connections**), `1 MiB` write batching, `spawn_blocking` SHA-256 verification, crash-safe **`ETag` / `Last-Modified` / `Content-Length`** resume validation, automatic single-stream fallback when an HTTP/2 CDN rejects an initial burst, HTTP/SOCKS5 proxy support, **Refresh Expired Link** (resume without losing downloaded bytes), persistent Pause/Resume, offline auto-pause (`NWPathMonitor`), and scheduler + post-queue quit.
- **Hugging Face AI Model Downloader** — Paste a repo ID (`Qwen/Qwen3-8B`) or URL, pick GGUF/Safetensors files with quant labels, optional mirrors (`hf-mirror.com`) & gated HF tokens, and automatic LFS **`SHA-256`** verification.
- **BitTorrent & Magnet Support** — Pure-Rust bencode & SHA-1 `info_hash` parser with file list/tracker inspection and live `aria2c` downloading (`brew install aria2` / `winget install aria2.aria2`, zero-seed mode).
- **Video & Audio Downloader (`yt-dlp`)** — Probe qualities and download MP4 or MP3 from 1,800+ sites safely via `yt-dlp` + `ffmpeg` (zero shell injection).
- **Multi-Part Grouping & Archive Extraction** — Collapses split archives (`.part01.rar`..`.part13.rar`, `.001`..`.00N`) into one card and auto-extracts from Part 1 only after every part completes. Extracts `.zip` (AES-256) and `.tar.gz` natively in Rust plus bundled `unar` (`LGPL-2.1`) for `.rar`/`.7z`. Detects password hints printed on the source page or saved list.
- **AI Agent Integration (MCP)** — First-launch **One-Click Connect Wizard** for **Antigravity**, **Claude Code / Desktop**, **Codex CLI**, and **Cursor** (non-destructive merge + `.bak` backup) via the bundled `linkharbor-mcp` stdio server (`Contents/Helpers/linkharbor-mcp`). Includes `download_and_wait`, `smart_scan_and_download`, `expected_sha256` verification, live `127.0.0.1` Bearer-token bridge (shows `AI` badge live in the app!), and manual copy configs in **Settings → AI / MCP**.
- **Browser Extension & Native macOS UX** — Includes a Manifest V3 extension (`browser-extension/`) using the `linkharbor://` URL scheme, Quick Look (`Space`), actionable notifications (`Open` / `Reveal` / `Extract`), GitHub Releases update checker, Homebrew cask template (`packaging/homebrew/linkharbor.rb`), and 5 languages (**English** default, **فارسی RTL**, **简体中文**, **Deutsch**, **Français**).

---

## Benchmarks / بنچمارک

Measured honestly on **Apple A18 Pro (6 cores), macOS 27.3.1 (arm64)** with `release` builds and post-download **SHA-256** verification on every run (2026-12-29):

```bash
cargo run --offline --release --manifest-path rust-core/Cargo.toml --example benchmark
```

### Local Loopback (256 MiB — pure engine & disk ceiling, zero network limit)
| Tool | Segs | Time | Throughput | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| `curl` (single stream) | 1 | `0.18 s` | `1,395.2 MiB/s` | OK |
| **LinkHarbor (`1×`)** | 1 | **`0.11 s`** | **`2,428.5 MiB/s`** (1.74×) | OK |
| LinkHarbor (`8×`, work-stealing) | 10 | `0.17 s` | `1,494.2 MiB/s` (1.07×) | OK |
| LinkHarbor (`16×`) | 16 | `0.19 s` | `1,317.1 MiB/s` | OK |
| LinkHarbor (`32×`) | 32 | `0.19 s` | `1,357.3 MiB/s` | OK |

### Public HTTPS (`cachefly.cachefly.net/100mb.test` — 100 MiB, HTTP/2)
Reference SHA-256: `28614fccd52ff53e2d603c8a1968d2c5d3249d2796be558ff9749e3d172d5a8a`

| Tool | Segs | Time | Throughput | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| `curl` (single stream) | 1 | `14.25 s` | `7.0 MiB/s` | OK |
| LinkHarbor (`1×`) | 1 | `17.69 s` | `5.7 MiB/s` | OK |
| **LinkHarbor (`4×`, work-stealing)** | 6 | **`14.52 s`** | **`6.9 MiB/s`** | OK |
| LinkHarbor (`8×`) | 8 | `16.02 s` | `6.2 MiB/s` | OK |
| LinkHarbor (`16×`) | 16 | `16.70 s` | `6.0 MiB/s` | OK |

> **Takeaway:** On pure I/O ceiling, LinkHarbor (`1×`) hits **2,428.5 MiB/s** — **1.74× faster than `curl`** — confirming the engine itself isn't the bottleneck. Over a real WAN link capped around `~7 MiB/s`, `4×` matches `curl` while higher worker counts add slight per-stream coordination overhead (multi-stream shines most when a server throttles speed per connection or on high-latency gigabit links).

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
bash scripts/make_release.sh 1.3.1
```

> **Note:** New GitHub Releases are built and uploaded automatically via [.github/workflows/release.yml](.github/workflows/release.yml) whenever a tag matching `v*` (e.g. `v1.0.1`) is pushed.

---

## License
- LinkHarbor code is licensed under the [MIT License](LICENSE).
- Bundled `unar` helper (`Contents/Helpers/unar`) is licensed under **LGPL-2.1** — see [THIRD_PARTY_NOTICES.txt](macos-app/Resources/THIRD_PARTY_NOTICES.txt).
