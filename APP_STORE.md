# Mac App Store Publishing Guide — LinkHarbor

این راهنما مراحل کامل آماده‌سازی، امضا، تست StoreKit 2 و انتشار **LinkHarbor** در **Mac App Store** را به صورت خلاصه و دقیق توضیح می‌دهد.

## 1. پیش‌نیازهای اپل
1. عضویت فعال در **Apple Developer Program** (سالانه \$99).
2. نصب **Xcode کامل** از Mac App Store (برای Archive، امضا و ارسال به App Store Connect).
3. نصب اختیاری `xcodegen` (`brew install xcodegen`) برای ساخت پروژه `.xcodeproj` از روی `project.yml`.

## 2. ساخت نسخه Universal Binary (Apple Silicon + Intel) — اختیاری ولی پیشنهادی
اگر می‌خواهید مک‌های اینتلی هم پشتیبانی شوند:
```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin --manifest-path rust-core/Cargo.toml
cargo build --release --target x86_64-apple-darwin --manifest-path rust-core/Cargo.toml
lipo -create \
  rust-core/target/aarch64-apple-darwin/release/liblinkharbor_core.a \
  rust-core/target/x86_64-apple-darwin/release/liblinkharbor_core.a \
  -output rust-core/target/release/liblinkharbor_core.a
```

## 3. ساخت پروژه Xcode
```bash
xcodegen generate
open LinkHarbor.xcodeproj
```
در Xcode:
- **Signing & Capabilities** → Team خود را انتخاب کنید و Bundle Identifier دلخواهتان (مثلاً `com.yourstudio.linkharbor`) را تنظیم کنید.
- مطمئن شوید **App Sandbox** و **Hardened Runtime** فعال هستند.
- مطمئن شوید `LinkHarbor.entitlements` شامل این دسترسی‌ها است:
  - `com.apple.security.app-sandbox` (`true`)
  - `com.apple.security.network.client` (`true`)
  - `com.apple.security.files.user-selected.read-write` (`true`)
  - `com.apple.security.files.downloads.read-write` (`true`)
  - `com.apple.security.files.bookmarks.app-scope` (`true`)
- در **General → Frameworks**, مطمئن شوید `PrivacyInfo.xcprivacy` داخل Copy Bundle Resources قرار دارد.

## 4. تنظیم فروش (StoreKit 2 — پرداخت یک‌باره)
کد فروش در `macos-app/Sources/LinkHarbor/Core/StoreManager.swift` آماده است:
- **Product ID پیش‌فرض:** `com.linkharbor.pro.lifetime`
- نوع محصول در App Store Connect: **Non-Consumable** (خرید یک‌باره همیشگی).
- در نسخه `DEBUG` یک سوئیچ تست داخل `Settings → Pro` قرار دارد که در نسخه `Release` (App Store) خودکار حذف می‌شود.
- برای تست واقعی قبل از انتشار، در Xcode یک فایل `.storekit` Configuration بسازید و محصول `com.linkharbor.pro.lifetime` را با قیمت دلخواه اضافه کنید.

## 5. چک‌لیست مهم برای قبولی در App Review
- **DRM و کپی‌رایت:** LinkHarbor به‌طور عمدی ابزار دور زدن DRM یا دانلود از پلتفرم‌های محدودکننده (مثل YouTube) ندارد؛ این موضوع شانس رد شدن توسط Apple Review را به حداقل می‌رساند.
- **حریم خصوصی (App Privacy Label):** هیچ داده‌ای جمع‌آوری نمی‌شود (**Data Not Collected**)؛ فایل `PrivacyInfo.xcprivacy` آماده و اضافه شده است.
- **رمزنگاری (`ITSAppUsesNonExemptEncryption`):** اپلیکیشن فقط از TLS استاندارد (برای HTTPS) و SHA-256 برای بررسی سلامت فایل استفاده می‌کند. در App Store Connect پاسخ به سؤال Export Compliance معمولاً `No` (معاف / استاندارد) است.
- **کلید `NSAppTransportSecurity`:** در `Info.plist` مقدار `NSAllowsArbitraryLoads = true` برای پشتیبانی از لینک‌های قدیمی `http://` گذاشته شده است. در بخش **App Review Notes** به‌صراحت بنویسید: *"LinkHarbor is a general-purpose user-initiated HTTP/HTTPS download utility, so users may supply http:// URLs."*
- **لوکالیزیشن:** زبان‌های انگلیسی (`en` پیش‌فرض)، فارسی (`fa` با چیدمان راست‌به‌چپ RTL)، چینی ساده‌شده (`zh-Hans`)، آلمانی (`de`) و فرانسوی (`fr`) پشتیبانی می‌شوند. اگر زبان سیستم کاربر هیچ‌کدام از این‌ها نباشد، اپلیکیشن به‌صورت خودکار با انگلیسی اجرا می‌شود.
- **بسته‌بندی `unar` (LGPL-2.1):** فایل `project.yml` به‌صورت خودکار `Contents/Helpers/unar` را با `Helper.entitlements` (`app-sandbox` + `inherit`) و `Hardened Runtime` امضا می‌کند و `THIRD_PARTY_NOTICES.txt` داخل باندل قرار می‌گیرد. پیش از ارسال، در App Review Notes توضیح دهید که `unar` برای استخراج استاندارد آرشیوهای کاربر داخل Sandbox استفاده می‌شود و لایسنس LGPL-2.1 در `THIRD_PARTY_NOTICES.txt` درج شده است.
- **تولید نسخه Intel/Universal از `unar`:** اگر هدف شما پشتیبانی از مک‌های Intel هم هست، باینری Universal (`arm64` + `x86_64`) از `unar` و `liblinkharbor_core.a` بسازید.
- **قبل از ارسال:** در Build Settings روی `Release` و `Any Mac (arm64 / Universal)` تنظیم کنید → **Product → Archive** → **Distribute App → App Store Connect**.
