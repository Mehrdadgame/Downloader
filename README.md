# LinkHarbor

A fast, **100% free & open** native macOS download manager powered by **SwiftUI** and a high-performance **Rust** core engine (`linkharbor-core`).  
دانلودر بومی، **کاملاً رایگان** و سریع برای مک با رابط کاربری **SwiftUI** و هسته **Rust**.

## Features / امکانات
- **Smart Page Link Scanner** — Paste any webpage URL (supports `#fragment` sections like `#dlbox`), multiple direct URLs, or raw HTML; extracts real download files while filtering trackers and boilerplate.
- **Toggleable File-Type Chips** — Turn extensions like `.RAR`, `.ZIP`, `.PDF`, `.MP4`, `.JPG` on or off with live counts and sizes so only your target files are downloaded.
- **Built-in Interactive Browser (`WKWebView`)** — Opens JS-rendered or verification-gated download boxes directly inside a visible window; click links to download or extract the rendered DOM with one click (never bypasses site protections).
- **Turbo Rust Download Engine** — HTTP/2 adaptive flow windows (`4 MB / 16 MB`), dynamic work-stealing chunk splitting, up to **10 concurrent downloads × 16 parallel connections**, `256 KB` write batching, real Pause/Resume across restarts, global speed limiter, auto-retry, and SHA-256 verification.
- **Archive Extraction & Page Password Hints** — Extracts `.zip` (including AES-256), `.tar`, `.tar.gz` natively in Rust, and bundles `unar` (LGPL-2.1) at `Contents/Helpers/unar` with sandbox inheritance for `.rar`, `.part1.rar`, `.7z`, and encrypted archives. Detects password hints printed on the source webpage and supports a saved passwords list (no cracking/brute-forcing).
- **5 Languages (English Default)** — Automatically uses your macOS language if supported (**English**, **فارسی (RTL)**, **简体中文**, **Deutsch**, **Français**), otherwise defaults to **English**.
- **Native macOS UX & Themes** — Translucent `NavigationSplitView`, live bandwidth sparkline, Menu Bar companion, Drag & Drop, respectful clipboard banner, System/Light/Dark appearance, and 5 accent palettes.

## Install from GitHub Releases
1. Download `LinkHarbor-v1.0.0-arm64.dmg` (or `.zip`) from the **Releases** page.
2. Drag **LinkHarbor.app** to **Applications**.
3. Because GitHub releases aren't notarized with a paid Apple Developer ID yet, on first launch **Right-Click → Open** (or run `xattr -cr /Applications/LinkHarbor.app`).
   *(No need to install `unar` or Homebrew — `unar` is already bundled inside the app.)*

## Build & Package Release
```bash
# Run all Rust unit + integration tests
make test

# Build dist/LinkHarbor.app (macOS 14.0+ arm64)
make app

# Build DMG + ZIP + SHA-256 checksums for GitHub Releases
bash scripts/make_release.sh 1.0.0
```

## Donate / حمایت اختیاری
LinkHarbor is free with **zero locked features and zero telemetry**. If it saves you time, crypto donations are warmly appreciated:

| Network | Address |
| --- | --- |
| **Polygon** | `0x64540263889301A16704e671043613B48308ce4D` |
| **Solana** | `FErnPm7WKahuk4dL7WnUFvi33gzW4gaxedJnBZBhcyVs` |
| **BNB Smart Chain (BEP-20)** | `0x64540263889301A16704e671043613B48308ce4D` |
| **Base** | `0x64540263889301A16704e671043613B48308ce4D` |

Edit links in [DonationLinks.swift](macos-app/Sources/LinkHarbor/Core/DonationLinks.swift) and [.github/FUNDING.yml](.github/FUNDING.yml).

## License
LinkHarbor code is licensed under the [MIT License](LICENSE).  
Bundled `unar` helper (`Contents/Helpers/unar`) is licensed under **LGPL-2.1** — see [THIRD_PARTY_NOTICES.txt](macos-app/Resources/THIRD_PARTY_NOTICES.txt).
