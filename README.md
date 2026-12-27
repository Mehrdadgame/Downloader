<p align="center">
  <img src="assets/icon.png" width="112" height="112" alt="LinkHarbor icon" />
</p>

<h1 align="center">LinkHarbor</h1>

<p align="center">
  Fast, <strong>100% free</strong> native macOS download manager powered by <strong>SwiftUI</strong> and a <strong>Rust</strong> turbo engine.<br/>
  دانلودر بومی، <strong>کاملاً رایگان</strong> و پرسرعت مک با رابط <strong>SwiftUI</strong> و هسته <strong>Rust</strong>.
</p>

<p align="center">
  <a href="https://github.com/Mehrdadgame/Downloader/releases/latest">
    <img src="https://img.shields.io/github/v/release/Mehrdadgame/Downloader?label=Download%20Latest&color=0D8F8C&style=for-the-badge" alt="Download Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/macOS-14.0%2B%20(Apple%20Silicon)-111827?style=for-the-badge" alt="macOS 14+" />
  <img src="https://img.shields.io/badge/Engine-Rust%20%2B%20SwiftUI-C26D00?style=for-the-badge" alt="Rust + SwiftUI" />
  <img src="https://img.shields.io/badge/License-MIT-2563EB?style=for-the-badge" alt="MIT License" />
</p>

---

## Download Latest / دانلود آخرین نسخه

- **Latest Release:** [Download `LinkHarbor-arm64.dmg` from Releases](https://github.com/Mehrdadgame/Downloader/releases/latest)
- Drag **LinkHarbor.app** into **Applications**.
- **First launch (macOS Gatekeeper):** Because this release is free and not notarized with a paid Apple Developer ID yet, **Right-Click → Open** on the first launch (or run `xattr -cr /Applications/LinkHarbor.app`).
- **No external dependencies:** `unar` (`LGPL-2.1`) is bundled inside `LinkHarbor.app/Contents/Helpers/unar` with App Sandbox inheritance — nothing extra to install!

---

## Features / امکانات
- **Smart Page Link Scanner** — Paste a webpage URL (supports `#fragment` sections like `#dlbox`), multiple direct URLs, or raw HTML; extracts real download links while filtering trackers and page boilerplate.
- **Toggleable File-Type Chips** — Turn extensions like `.RAR`, `.ZIP`, `.PDF`, `.MP4`, `.JPG` on or off with live counts and sizes so only your target files are downloaded.
- **Built-in Interactive Browser (`WKWebView`)** — Opens JS-rendered or verification-gated download boxes directly inside a visible window; click links to download directly or extract the rendered DOM with one click (never bypasses site protections).
- **Turbo Rust Download Engine** — HTTP/2 adaptive flow windows (`4 MB / 16 MB`), dynamic work-stealing chunk splitting, up to **10 concurrent downloads × 16 parallel connections**, `256 KB` write batching, persistent Pause/Resume across restarts, global speed limiter, auto-retry, and SHA-256 verification.
- **Archive Extraction & Password Hints** — Extracts `.zip` (including AES-256), `.tar`, `.tar.gz` natively in Rust, and uses bundled `unar` for `.rar`, `.part1.rar`, `.7z`, and encrypted archives. Detects password hints printed on the source page and supports a saved passwords list (no brute-forcing).
- **5 Languages (English Default)** — Automatically uses your macOS primary language if supported (**English**, **فارسی (RTL)**, **简体中文**, **Deutsch**, **Français**); otherwise defaults to **English**.
- **Native macOS UX & Themes** — Translucent `NavigationSplitView`, live bandwidth sparkline, Menu Bar companion, Drag & Drop, respectful clipboard banner, System/Light/Dark appearance, and 5 accent palettes.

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
bash scripts/make_release.sh 1.0.0
```

> **Note:** New GitHub Releases are built and uploaded automatically via [.github/workflows/release.yml](.github/workflows/release.yml) whenever a tag matching `v*` (e.g. `v1.0.1`) is pushed.

---

## Donate / حمایت اختیاری
LinkHarbor is free with **zero locked features and zero telemetry**. If it saves you time, crypto donations are warmly appreciated:

| Network | Address |
| --- | --- |
| **Polygon** (`POL / USDT / USDC`) | `0x64540263889301A16704e671043613B48308ce4D` |
| **Solana** (`SOL / USDC / USDT`) | `FErnPm7WKahuk4dL7WnUFvi33gzW4gaxedJnBZBhcyVs` |
| **BNB Smart Chain** (`BEP-20`) | `0x64540263889301A16704e671043613B48308ce4D` |
| **Base** (`ETH / USDC`) | `0x64540263889301A16704e671043613B48308ce4D` |

## License
- LinkHarbor code is licensed under the [MIT License](LICENSE).
- Bundled `unar` helper (`Contents/Helpers/unar`) is licensed under **LGPL-2.1** — see [THIRD_PARTY_NOTICES.txt](macos-app/Resources/THIRD_PARTY_NOTICES.txt).
