import Foundation
import SwiftUI

public enum AppLanguage: String, CaseIterable, Identifiable, Codable {
    case system
    case english
    case persian
    case chineseSimplified = "zh-Hans"
    case german = "de"
    case french = "fr"

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .system: return "System"
        case .english: return "English"
        case .persian: return "فارسی"
        case .chineseSimplified: return "简体中文"
        case .german: return "Deutsch"
        case .french: return "Français"
        }
    }

    public var resolvedCode: String {
        switch self {
        case .english: return "en"
        case .persian: return "fa"
        case .chineseSimplified: return "zh-Hans"
        case .german: return "de"
        case .french: return "fr"
        case .system:
            // Match the system's primary language only if supported; otherwise default to English.
            let primary = (Locale.preferredLanguages.first ?? "en").lowercased()
            if primary.hasPrefix("fa") { return "fa" }
            if primary.hasPrefix("de") { return "de" }
            if primary.hasPrefix("fr") { return "fr" }
            if primary.hasPrefix("zh-hans") || primary == "zh" || primary.hasPrefix("zh-cn") || primary.hasPrefix("zh-sg") || primary.hasPrefix("zh-my") {
                return "zh-Hans"
            }
            return "en"
        }
    }

    public var isRTL: Bool { resolvedCode == "fa" }

    public var locale: Locale {
        switch resolvedCode {
        case "fa": return Locale(identifier: "fa_IR")
        case "zh-Hans": return Locale(identifier: "zh_CN")
        case "de": return Locale(identifier: "de_DE")
        case "fr": return Locale(identifier: "fr_FR")
        default: return Locale(identifier: "en_US")
        }
    }
}

public struct L10n: Sendable {
    public let lang: String
    public var isFA: Bool { lang == "fa" }
    public var isZH: Bool { lang == "zh-Hans" }
    public var isDE: Bool { lang == "de" }
    public var isFR: Bool { lang == "fr" }
    public var isRTL: Bool { isFA }

    public var locale: Locale {
        switch lang {
        case "fa": return Locale(identifier: "fa_IR")
        case "zh-Hans": return Locale(identifier: "zh_CN")
        case "de": return Locale(identifier: "de_DE")
        case "fr": return Locale(identifier: "fr_FR")
        default: return Locale(identifier: "en_US")
        }
    }

    public init(_ language: AppLanguage) {
        self.lang = language.resolvedCode
    }

    private func t(_ en: String, _ fa: String, _ zh: String, _ de: String, _ fr: String) -> String {
        switch lang {
        case "fa": return fa
        case "zh-Hans": return zh
        case "de": return de
        case "fr": return fr
        default: return en
        }
    }

    // App & General
    public var appName: String { "LinkHarbor" }
    public var appTagline: String {
        t(
            "Smart Page Link Downloader",
            "دانلودر هوشمند لینک‌های وب",
            "智能网页链接下载器",
            "Intelligenter Seiten-Downloader",
            "Téléchargeur intelligent de liens web"
        )
    }
    public var ok: String { t("OK", "تأیید", "好", "OK", "OK") }
    public var cancel: String { t("Cancel", "انصراف", "取消", "Abbrechen", "Annuler") }
    public var close: String { t("Close", "بستن", "关闭", "Schließen", "Fermer") }
    public var save: String { t("Save", "ذخیره", "保存", "Speichern", "Enregistrer") }
    public var done: String { t("Done", "انجام شد", "完成", "Fertig", "Terminé") }
    public var delete: String { t("Delete", "حذف", "删除", "Löschen", "Supprimer") }
    public var retry: String { t("Retry", "تلاش مجدد", "重试", "Wiederholen", "Réessayer") }
    public var copyURL: String { t("Copy Link", "کپی لینک", "复制链接", "Link kopieren", "Copier le lien") }
    public var openFile: String { t("Open File", "باز کردن فایل", "打开文件", "Datei öffnen", "Ouvrir le fichier") }
    public var revealInFinder: String { t("Reveal in Finder", "نمایش در Finder", "在访达中显示", "Im Finder zeigen", "Afficher dans le Finder") }
    public var removeFromList: String { t("Remove from List", "حذف از لیست", "从列表移除", "Aus Liste entfernen", "Retirer de la liste") }
    public var deleteWithFile: String { t("Delete File & Entry", "حذف فایل و رکورد", "删除文件及记录", "Datei & Eintrag löschen", "Supprimer fichier et entrée") }
    public var searchPlaceholder: String { t("Search downloads…", "جستجو در دانلودها…", "搜索下载任务…", "Downloads suchen…", "Rechercher…") }
    public var dismiss: String { t("Dismiss", "بستن", "忽略", "Ausblenden", "Fermer") }

    // Sidebar
    public var library: String { t("Downloads", "دانلودها", "下载", "Downloads", "Téléchargements") }
    public var categories: String { t("Categories", "دسته‌بندی‌ها", "分类", "Kategorien", "Catégories") }
    public var allDownloads: String { t("All", "همه", "全部", "Alle", "Tout") }
    public var active: String { t("Active", "فعال", "进行中", "Aktiv", "Actifs") }
    public var queued: String { t("Queued", "در صف", "排队中", "Warteschlange", "En file") }
    public var paused: String { t("Paused", "متوقف‌شده", "已暂停", "Pausiert", "En pause") }
    public var completed: String { t("Completed", "تکمیل‌شده", "已完成", "Abgeschlossen", "Terminés") }
    public var failed: String { t("Failed", "ناموفق", "失败", "Fehlgeschlagen", "Échecs") }
    public var liveBandwidth: String { t("Live Bandwidth", "سرعت لحظه‌ای", "实时带宽", "Aktuelle Rate", "Débit en direct") }
    public var totalSaved: String { t("Total", "کل دانلود", "总计", "Gesamt", "Total") }
    public var unlimited: String { t("Unlimited", "نامحدود", "无限制", "Unbegrenzt", "Illimité") }

    public func categoryName(_ cat: FileCategory) -> String {
        switch cat {
        case .videos: return t("Videos", "ویدیوها", "视频", "Videos", "Vidéos")
        case .audio: return t("Audio", "صوتی", "音频", "Audio", "Audio")
        case .images: return t("Images", "تصاویر", "图片", "Bilder", "Images")
        case .documents: return t("Documents", "اسناد", "文档", "Dokumente", "Documents")
        case .archives: return t("Archives", "فشرده", "压缩包", "Archive", "Archives")
        case .software: return t("Software", "نرم‌افزار", "软件", "Software", "Logiciels")
        case .code: return t("Code & Data", "کد و داده", "代码与数据", "Code & Daten", "Code et données")
        case .other: return t("Other", "سایر", "其他", "Sonstige", "Autres")
        }
    }

    public func statusName(_ status: DownloadStatus) -> String {
        switch status {
        case .queued: return t("Queued", "در صف", "排队中", "Warteschlange", "En file")
        case .connecting: return t("Connecting…", "در حال اتصال…", "连接中…", "Verbinde…", "Connexion…")
        case .downloading: return t("Downloading", "در حال دانلود", "下载中", "Wird geladen", "Téléchargement")
        case .paused: return t("Paused", "متوقف‌شده", "已暂停", "Pausiert", "En pause")
        case .completed: return t("Completed", "تکمیل‌شده", "已完成", "Fertig", "Terminé")
        case .failed: return t("Failed", "ناموفق", "失败", "Fehler", "Échec")
        case .canceled: return t("Canceled", "لغو‌شده", "已取消", "Abgebrochen", "Annulé")
        }
    }

    // Toolbar
    public var scanPage: String { t("Scan Page", "اسکن صفحه", "扫描网页", "Seite scannen", "Analyser la page") }
    public var pauseAll: String { t("Pause All", "توقف همه", "全部暂停", "Alle pausieren", "Tout suspendre") }
    public var resumeAll: String { t("Resume All", "ادامه همه", "全部继续", "Alle fortsetzen", "Tout reprendre") }
    public var clearCompleted: String { t("Clear Completed", "پاک‌کردن تکمیل‌شده‌ها", "清除已完成", "Fertige löschen", "Effacer terminés") }
    public var inspector: String { t("Inspector", "جزئیات", "检查器", "Inspektor", "Inspecteur") }
    public var settings: String { t("Settings", "تنظیمات", "设置", "Einstellungen", "Réglages") }
    public var pause: String { t("Pause", "توقف", "暂停", "Pause", "Pause") }
    public var resume: String { t("Resume", "ادامه", "继续", "Fortsetzen", "Reprendre") }

    // Empty & Drag-Drop
    public var emptyTitle: String { t("Ready to Harvest Links", "آماده دریافت لینک‌ها", "准备提取下载链接", "Bereit zum Sammeln", "Prêt à extraire") }
    public var emptySubtitle: String {
        t(
            "Paste a webpage URL to discover every downloadable file automatically, or drop links right here.",
            "آدرس صفحه مورد نظر را وارد کنید تا لینک‌های دانلود به‌صورت هوشمند پیدا شوند، یا لینک‌ها را اینجا رها کنید.",
            "粘贴网页地址以自动发现可下载文件，或直接将链接拖放到此处。",
            "Füge eine Seiten-URL ein, um alle Downloads automatisch zu erkennen, oder ziehe Links hierher.",
            "Collez une URL de page pour détecter automatiquement les fichiers, ou déposez des liens ici."
        )
    }
    public var quickURLPlaceholder: String { "https://example.com/downloads" }
    public var dropToScan: String {
        t(
            "Drop link to scan or download",
            "لینک را رها کنید تا اسکن یا دانلود شود",
            "拖放链接以扫描或下载",
            "Link ablegen zum Scannen oder Laden",
            "Déposez le lien pour analyser ou télécharger"
        )
    }
    public var clipboardDetected: String {
        t(
            "URL detected in clipboard",
            "یک لینک در کلیپ‌بورد پیدا شد",
            "检测到剪贴板中有链接",
            "URL in der Zwischenablage erkannt",
            "URL détectée dans le presse-papiers"
        )
    }
    public var directDownload: String { t("Download", "دانلود مستقیم", "直接下载", "Laden", "Télécharger") }

    // Scanner Sheet
    public var scannerTitle: String { t("Smart Page Scanner", "اسکنر هوشمند صفحه", "智能网页扫描器", "Intelligenter Scanner", "Analyseur intelligent") }
    public var modeWebpage: String { t("Webpage URL", "آدرس صفحه وب", "网页链接", "Webseite", "Page web") }
    public var modeBatch: String { t("Multiple URLs", "چند لینک مستقیم", "批量链接", "Mehrere URLs", "URL multiples") }
    public var modeHTML: String { t("Raw HTML", "کد HTML خام", "原始 HTML", "HTML-Quelltext", "HTML brut") }
    public var paste: String { t("Paste", "چسباندن", "粘贴", "Einfügen", "Coller") }
    public var scanButton: String { t("Scan", "اسکن", "扫描", "Scannen", "Analyser") }
    public var scanning: String { t("Scanning page…", "در حال اسکن صفحه…", "正在扫描…", "Scanne Seite…", "Analyse en cours…") }
    public var probeSizes: String { t("Probe Sizes", "بررسی حجم و نام", "探测大小", "Größe prüfen", "Vérifier tailles") }
    public var probing: String { t("Probing…", "در حال بررسی…", "探测中…", "Prüfe…", "Vérification…") }
    public var batchPlaceholder: String {
        t("Paste one URL per line…", "در هر خط یک لینک قرار دهید…", "每行粘贴一个链接…", "Eine URL pro Zeile einfügen…", "Collez une URL par ligne…")
    }
    public var htmlPlaceholder: String {
        t("Paste HTML source code to extract links locally…", "کد HTML صفحه را اینجا بچسبانید تا لینک‌ها استخراج شوند…", "粘贴 HTML 源代码以在本地提取链接…", "HTML-Quelltext einfügen, um Links lokal zu extrahieren…", "Collez le code HTML pour extraire les liens localement…")
    }
    public var baseURLOptional: String {
        t("Base URL (optional, for relative links)", "آدرس پایه (اختیاری، برای لینک‌های نسبی)", "基础链接（可选，用于相对地址）", "Basis-URL (optional, für relative Links)", "URL de base (optionnel, liens relatifs)")
    }
    public var filterLinksPlaceholder: String {
        t("Filter by name or URL…", "فیلتر بر اساس نام یا آدرس…", "按文件名或链接过滤…", "Nach Name oder URL filtern…", "Filtrer par nom ou URL…")
    }
    public var fileTypesLabel: String {
        t("File Types", "انواع فایل", "文件类型", "Dateitypen", "Types de fichiers")
    }
    public var resetTypes: String {
        t("Reset", "بازنشانی", "重置", "Zurücksetzen", "Réinitialiser")
    }
    public var regexFilter: String { t("Regex", "رجکس (Regex)", "正则", "Regex", "Regex") }
    public var includeImages: String { t("Images", "تصاویر", "图片", "Bilder", "Images") }
    public var includeAssets: String { t("Page Assets", "فایل‌های صفحه", "页面资源", "Seitenressourcen", "Ressources") }
    public var hideDuplicates: String { t("Hide Duplicates", "مخفی‌کردن تکراری‌ها", "隐藏重复项", "Duplikate ausblenden", "Masquer doublons") }
    public var selectAll: String { t("Select All", "انتخاب همه", "全选", "Alle auswählen", "Tout sélectionner") }
    public var deselectAll: String { t("Clear Selection", "لغو انتخاب", "取消全选", "Auswahl aufheben", "Tout désélectionner") }
    public var duplicateBadge: String { t("Duplicate", "تکراری", "重复", "Duplikat", "Doublon") }
    public var resumableBadge: String { t("Resumable", "قابل ادامه", "支持续传", "Fortsetzbar", "Reprise possible") }
    public var destination: String { t("Save to", "ذخیره در", "保存到", "Speichern in", "Enregistrer dans") }
    public var chooseFolder: String { t("Choose…", "انتخاب…", "选择…", "Auswählen…", "Choisir…") }
    public var autoCategorize: String { t("Sort by Category Folder", "دسته‌بندی خودکار پوشه", "按分类创建文件夹", "Nach Kategorie ordnen", "Trier par dossier") }
    public var startImmediately: String { t("Start Immediately", "شروع فوری دانلود", "立即开始下载", "Sofort starten", "Démarrer aussitôt") }
    public var addPaused: String { t("Add to Queue (Paused)", "افزودن به صف (متوقف)", "加入队列（暂停）", "Zur Warteschlange (Pausiert)", "Ajouter en pause") }
    public var downloadSelected: String { t("Download Selected", "دانلود موارد انتخاب‌شده", "下载所选", "Auswahl laden", "Télécharger la sélection") }
    public var scanHint: String {
        t(
            "Enter a webpage link above and click Scan. LinkHarbor only extracts standard accessible files and respects platform restrictions.",
            "آدرس صفحه را بالا وارد کنید و دکمه اسکن را بزنید. LinkHarbor تنها فایل‌های استاندارد و در دسترس صفحه را استخراج می‌کند.",
            "在上方输入网页链接并点击扫描。LinkHarbor 仅提取页面上可公开访问的标准文件。",
            "Gib oben einen Link ein und klicke auf Scannen. LinkHarbor extrahiert nur regulär zugängliche Dateien.",
            "Saisissez un lien ci-dessus puis cliquez sur Analyser. LinkHarbor n'extrait que les fichiers accessibles."
        )
    }
    public var noLinksFound: String {
        t("No matching downloadable links found.", "لینک دانلود مناسبی پیدا نشد.", "未找到匹配的可下载链接。", "Keine passenden Download-Links gefunden.", "Aucun lien téléchargeable correspondant.")
    }
    public var openInBrowser: String {
        t("Open in Built-in Browser", "باز کردن در مرورگر داخلی", "在内置浏览器打开", "Im internen Browser öffnen", "Ouvrir dans le navigateur")
    }
    public var browserDetectedTitle: String {
        t("JavaScript / Verification Required", "نیاز به بارگذاری با مرورگر داخلی", "需要 JavaScript / 交互验证", "JavaScript / Prüfung erforderlich", "JavaScript / Vérification requise")
    }
    public var browserDetectedBody: String {
        t(
            "This page loads its download box via JavaScript or an interactive check. Open it inside LinkHarbor's browser, complete any check yourself, then click Extract Links.",
            "لینک‌های دانلود این صفحه با جاوااسکریپت یا بررسی تعاملی بارگذاری می‌شوند. صفحه را در مرورگر داخلی LinkHarbor باز کنید، پس از نمایان شدن لینک‌ها (و انجام بررسی توسط خودتان)، «استخراج لینک‌ها» را بزنید.",
            "此页面通过 JavaScript 或交互式验证加载下载区。请在内置浏览器中打开，自行完成验证后点击“提取链接”。",
            "Diese Seite lädt Download-Links per JavaScript oder Prüfung. Öffne sie im internen Browser und klicke danach auf „Links extrahieren“.",
            "Cette page charge ses liens via JavaScript ou une vérification. Ouvrez-la dans le navigateur intégré puis cliquez sur « Extraire les liens »."
        )
    }
    public var extractFromBrowser: String {
        t("Extract Links", "استخراج لینک‌ها", "提取链接", "Links extrahieren", "Extraire les liens")
    }
    public var browserHint: String {
        t(
            "Wait until download links appear (or click a link directly to send it to LinkHarbor), then click Extract Links.",
            "صبر کنید تا لینک‌های دانلود ظاهر شوند (یا مستقیم روی لینک دانلود کلیک کنید)، سپس «استخراج لینک‌ها» را بزنید.",
            "等待下载链接出现（或直接点击链接加入下载队列），然后点击“提取链接”。",
            "Warte, bis die Links erscheinen (oder klicke direkt auf einen Download-Link), dann „Links extrahieren“.",
            "Attendez l'apparition des liens (ou cliquez directement sur un lien), puis cliquez sur « Extraire les liens »."
        )
    }
    public var targetSectionBadge: String {
        t("Download Box", "باکس دانلود", "下载区", "Download-Box", "Zone de téléchargement")
    }

    public func downloadCount(_ n: Int) -> String {
        t("Download (\(n))", "دانلود (\(n))", "下载 (\(n))", "Laden (\(n))", "Télécharger (\(n))")
    }

    public func selectedSummary(_ count: Int, _ bytes: UInt64) -> String {
        if bytes > 0 {
            return t(
                "\(count) selected • \(ByteFormat.bytes(bytes))",
                "\(count) انتخاب شده • \(ByteFormat.bytes(bytes))",
                "已选 \(count) 项 • \(ByteFormat.bytes(bytes))",
                "\(count) ausgewählt • \(ByteFormat.bytes(bytes))",
                "\(count) sélectionnés • \(ByteFormat.bytes(bytes))"
            )
        }
        return t(
            "\(count) selected",
            "\(count) انتخاب شده",
            "已选 \(count) 项",
            "\(count) ausgewählt",
            "\(count) sélectionnés"
        )
    }

    // Inspector
    public var selectAnItem: String {
        t("Select a download to inspect details.", "برای مشاهده جزئیات، یک دانلود را انتخاب کنید.", "选择一个下载任务以查看详情。", "Wähle einen Download für Details.", "Sélectionnez un élément.")
    }
    public var segmentsTitle: String { t("Parallel Segments", "بخش‌های موازی دانلود", "并行分段", "Parallele Segmente", "Segments parallèles") }
    public var sourceURL: String { t("Source URL", "لینک مبدأ", "来源地址", "Quell-URL", "URL source") }
    public var finalURL: String { t("Final URL", "لینک نهایی", "最终地址", "Ziel-URL", "URL finale") }
    public var sourcePage: String { t("Found on Page", "صفحه مرجع", "来源页面", "Gefunden auf", "Page source") }
    public var saveLocation: String { t("Save Location", "محل ذخیره", "保存位置", "Speicherort", "Emplacement") }
    public var fileType: String { t("MIME Type", "نوع فایل (MIME)", "MIME 类型", "MIME-Typ", "Type MIME") }
    public var integritySHA: String { t("SHA-256 Integrity", "اعتبارسنجی SHA-256", "SHA-256 校验", "SHA-256-Prüfsumme", "Intégrité SHA-256") }
    public var verifySHA: String { t("Verify SHA-256", "محاسبه SHA-256", "计算 SHA-256", "SHA-256 prüfen", "Vérifier SHA-256") }
    public var shaCopied: String { t("SHA-256 copied", "هش SHA-256 کپی شد", "已复制 SHA-256", "SHA-256 kopiert", "SHA-256 copié") }
    public var errorLabel: String { t("Error", "خطا", "错误", "Fehler", "Erreur") }

    // Settings
    public var tabGeneral: String { t("General", "عمومی", "通用", "Allgemein", "Général") }
    public var tabAppearance: String { t("Language & Theme", "زبان و تم", "语言与主题", "Sprache & Design", "Langue & Thème") }
    public var tabDownloads: String { t("Engine", "موتور دانلود", "下载引擎", "Engine", "Moteur") }
    public var tabPro: String { t("Support", "حمایت", "支持", "Unterstützen", "Soutenir") }

    public var language: String { t("Language", "زبان رابط کاربری", "界面语言", "Sprache", "Langue") }
    public var appearanceMode: String { t("Appearance", "حالت ظاهری", "外观模式", "Erscheinungsbild", "Apparence") }
    public var accentTheme: String { t("Accent Theme", "تم رنگی", "主题配色", "Akzentfarbe", "Thème d'accent") }
    public var compactRows: String { t("Compact Rows", "نمایش فشرده ردیف‌ها", "紧凑列表", "Kompakte Zeilen", "Lignes compactes") }
    public var clipboardMonitor: String {
        t(
            "Suggest URLs copied to clipboard",
            "پیشنهاد خودکار لینک‌های کپی‌شده در کلیپ‌بورد",
            "提示剪贴板中复制的链接",
            "Kopierte URLs vorschlagen",
            "Suggérer les URL copiées"
        )
    }
    public var notificationsEnabled: String {
        t(
            "Notify when downloads finish",
            "ارسال اعلان پس از تکمیل دانلود",
            "下载完成时发送通知",
            "Bei Abschluss benachrichtigen",
            "Notifier à la fin"
        )
    }
    public var defaultFolder: String { t("Default Download Folder", "پوشه پیش‌فرض دانلود", "默认下载文件夹", "Standard-Downloadordner", "Dossier par défaut") }
    public var maxConcurrent: String { t("Max Concurrent Downloads", "حداکثر دانلود همزمان", "最大同时下载数", "Max. gleichzeitige Downloads", "Téléchargements simultanés") }
    public var segmentsPerFile: String { t("Max Parallel Connections", "حداکثر اتصالات موازی", "单文件最大连接数", "Max. parallele Verbindungen", "Connexions parallèles max.") }
    public var speedLimit: String { t("Global Speed Limit", "محدودیت سرعت کل", "全局限速", "Globales Tempolimit", "Limite globale") }
    public var speedLimitKB: String { t("KB/s (0 = unlimited)", "KB/s (۰ = نامحدود)", "KB/s（0 = 不限速）", "KB/s (0 = unbegrenzt)", "Ko/s (0 = illimité)") }
    public var maxRetries: String { t("Auto Retries", "تلاش مجدد خودکار", "自动重试次数", "Wiederholungsversuche", "Tentatives auto.") }
    public var autoChecksum: String {
        t(
            "Compute SHA-256 automatically (≤512 MB)",
            "محاسبه خودکار SHA-256 (تا ۵۱۲ مگابایت)",
            "自动计算 SHA-256（≤512 MB）",
            "SHA-256 automatisch berechnen (≤512 MB)",
            "Calculer SHA-256 auto. (≤512 Mo)"
        )
    }
    public var engineBoostNote: String {
        t(
            "Rust Turbo Engine: HTTP/2 Adaptive (4 MB / 16 MB flow windows) • Dynamic Work-Stealing • 256 KB Write Batching",
            "موتور توربو Rust: پنجره تطبیقی HTTP/2 (۴MB/۱۶MB) • تقسیم پویای بخش‌ها (Work-Stealing) • بافر نوشتن ۲۵۶KB",
            "Rust 极速引擎：HTTP/2 自适应窗口 (4MB/16MB) • 动态任务窃取分片 • 256KB 批量写入",
            "Rust-Turbo-Engine: HTTP/2 Adaptiv (4MB/16MB) • Dynamisches Work-Stealing • 256KB-Schreibpuffer",
            "Moteur Turbo Rust : HTTP/2 adaptatif (4 Mo/16 Mo) • Découpage dynamique • Tampon 256 Ko"
        )
    }
    public var exportHistory: String { t("Export History", "خروجی گرفتن از تاریخچه", "导出历史记录", "Verlauf exportieren", "Exporter l'historique") }
    public var exportJSON: String { t("Export JSON", "خروجی JSON", "导出 JSON", "JSON exportieren", "Exporter JSON") }
    public var exportCSV: String { t("Export CSV", "خروجی CSV", "导出 CSV", "CSV exportieren", "Exporter CSV") }
    public var privacyNote: String {
        t(
            "Zero telemetry. All download history stays strictly on your Mac inside the App Sandbox.",
            "بدون جمع‌آوری اطلاعات. تمام تاریخچه دانلود فقط روی مک شما و داخل App Sandbox ذخیره می‌شود.",
            "零遥测收集。所有下载记录仅保存在您的 Mac 应用沙盒内。",
            "Keine Telemetrie. Alle Verlaufsdaten bleiben lokal in der App-Sandbox.",
            "Zéro télémétrie. L'historique reste strictement dans le bac à sable local."
        )
    }

    // Appearance modes
    public func appearanceName(_ mode: AppearanceMode) -> String {
        switch mode {
        case .system: return t("System", "سیستم مک", "跟随系统", "System", "Système")
        case .light: return t("Light", "روشن", "浅色", "Hell", "Clair")
        case .dark: return t("Dark", "تیره", "深色", "Dunkel", "Sombre")
        }
    }

    public func accentName(_ accent: AccentTheme) -> String {
        switch accent {
        case .harborBlue: return t("Harbor Blue", "آبی بندر", "海港蓝", "Hafenblau", "Bleu Port")
        case .persianTeal: return t("Persian Teal", "فیروزه‌ای", "波斯青", "Persisches Petrol", "Turquoise")
        case .saffronAmber: return t("Saffron Amber", "زعفرانی", "藏红琥珀", "Safran-Bernstein", "Ambre Safran")
        case .royalViolet: return t("Royal Violet", "بنفش رویال", "皇家紫", "Königsviolett", "Violet Royal")
        case .forestEmerald: return t("Forest Emerald", "زمردی", "森翠绿", "Smaragdgrün", "Émeraude")
        }
    }

    // StoreKit / Pro
    public var proBadge: String { t("PRO", "حرفه‌ای", "PRO", "PRO", "PRO") }
    public var upgradeToPro: String { t("Upgrade to Pro", "ارتقا به نسخه حرفه‌ای", "升级至专业版", "Auf Pro upgraden", "Passer à Pro") }
    public var proUnlocked: String { t("LinkHarbor Pro Unlocked", "نسخه حرفه‌ای فعال است", "LinkHarbor 专业版已解锁", "LinkHarbor Pro aktiv", "LinkHarbor Pro activé") }
    public var proTitle: String { t("Unlock Full Rust Speed", "تمام قدرت موتور Rust را آزاد کنید", "释放 Rust 引擎全部速度", "Volle Rust-Geschwindigkeit", "Vitesse Rust maximale") }
    public var proSubtitle: String {
        t(
            "One-time Mac App Store purchase. No subscriptions, forever yours.",
            "پرداخت یک‌باره در Mac App Store. بدون اشتراک ماهانه، همیشه مال شما.",
            "Mac App Store 一次买断，无订阅，永久拥有。",
            "Einmaliger Kauf im Mac App Store. Kein Abo.",
            "Achat unique sur le Mac App Store. Sans abonnement."
        )
    }
    public var restorePurchases: String { t("Restore Purchases", "بازیابی خریدها", "恢复购买", "Käufe wiederherstellen", "Restaurer achats") }
    public var buyPro: String { t("Unlock Pro", "خرید نسخه حرفه‌ای", "解锁专业版", "Pro freischalten", "Débloquer Pro") }
    public var proLimitBanner: String {
        t(
            "Free tier uses up to 2 concurrent downloads & 2 connections/file. Upgrade to Pro for up to 10×16 turbo speed.",
            "نسخه رایگان تا ۲ دانلود همزمان و ۲ اتصال برای هر فایل دارد. با نسخه حرفه‌ای تا ۱۰×۱۶ سرعت را فعال کنید.",
            "免费版支持最多 2 个同时任务与 2 线程/文件，专业版最高解锁 10×16 极速。",
            "Gratis-Version: bis zu 2 Downloads × 2 Verbindungen. Pro: bis zu 10×16.",
            "Gratuit : 2 téléchargements × 2 connexions. Pro : jusqu'à 10×16."
        )
    }

    public var proFeatures: [(String, String, String)] {
        [
            ("bolt.horizontal.fill",
             t("Up to 16 Parallel Connections", "تا ۱۶ اتصال موازی برای هر فایل", "单文件最高 16 路并行连接", "Bis zu 16 parallele Verbindungen", "Jusqu'à 16 connexions parallèles"),
             t("Dynamic work-stealing maximizes peak speed.", "تقسیم پویای بخش‌ها برای حداکثر سرعت.", "动态任务窃取充分压榨带宽。", "Dynamisches Work-Stealing für Top-Speed.", "Découpage dynamique pour débit maximal.")),
            ("square.stack.3d.up.fill",
             t("Up to 10 Concurrent Downloads", "تا ۱۰ دانلود همزمان", "最高 10 个同时下载任务", "Bis zu 10 gleichzeitige Downloads", "Jusqu'à 10 téléchargements simultanés"),
             t("Harvest entire archives and document packs.", "دریافت سریع بسته‌های حجیم.", "轻松批量获取大型资源包。", "Ganze Archive schnell laden.", "Récupérez de gros packs facilement.")),
            ("gauge.with.needle.fill",
             t("Global Speed Limiter", "محدودیت سرعت سراسری", "全局速度限制", "Globales Tempolimit", "Limite de débit globale"),
             t("Keep video calls and browsing smooth.", "کنترل دقیق مصرف پهنای باند.", "保证会议与浏览流畅。", "Videocalls und Surfen flüssig halten.", "Gardez vos appels fluides.")),
            ("magnifyingglass.circle.fill",
             t("Regex & Batch Power Mode", "فیلتر Regex و حالت دسته‌ای", "正则筛选与批量模式", "Regex- & Stapel-Modus", "Mode Regex et par lots"),
             t("Precision filtering for complex pages.", "فیلتر حرفه‌ای صفحات شلوغ.", "复杂页面精准筛选。", "Präzise Filter für große Seiten.", "Filtrage précis des pages denses.")),
            ("checkmark.shield.fill",
             t("Auto SHA-256 & History Export", "بررسی SHA-256 و خروجی تاریخچه", "自动 SHA-256 与历史导出", "Auto-SHA-256 & Export", "SHA-256 auto. et export"),
             t("Export JSON/CSV and verify integrity.", "خروجی CSV/JSON و تضمین سلامت فایل.", "导出 JSON/CSV 并验证完整性。", "JSON/CSV exportieren & prüfen.", "Export JSON/CSV et vérification."))
        ]
    }
    // Free & Donate / Support
    public var supportCardTitle: String {
        t("Free & Open • Donate", "رایگان • حمایت مالی", "免费开源 • 赞助", "Kostenlos • Spenden", "Gratuit • Faire un don")
    }
    public var supportCardSubtitle: String {
        t("10×16 Turbo unlocked", "تمام امکانات باز است", "已解锁全部极速功能", "Volles Tempo aktiv", "Toutes fonctions actives")
    }
    public var supportTitle: String {
        t("Support LinkHarbor", "حمایت از LinkHarbor", "支持 LinkHarbor", "LinkHarbor unterstützen", "Soutenir LinkHarbor")
    }
    public var supportSubtitle: String {
        t(
            "LinkHarbor is 100% free with every feature unlocked. If it saves you time, consider starring on GitHub or buying me a coffee.",
            "LinkHarbor کاملاً رایگان است و تمام امکانات آن باز است. اگر برایتان مفید بود، می‌توانید با دادن Star در GitHub یا حمایت اختیاری از ادامه توسعه آن حمایت کنید.",
            "LinkHarbor 完全免费且所有功能全部解锁。如果对您有帮助，欢迎在 GitHub 点星或自愿赞助。",
            "LinkHarbor ist 100 % kostenlos mit allen Funktionen. Wenn es dir hilft, freue ich mich über einen Stern oder eine Spende.",
            "LinkHarbor est 100 % gratuit avec toutes les fonctions. S'il vous aide, laissez une étoile sur GitHub ou offrez un café."
        )
    }
    public var starOnGitHub: String {
        t("Star on GitHub", "ستاره دادن در GitHub", "在 GitHub 上点星", "Auf GitHub markieren", "Étoile sur GitHub")
    }
    public var localSupportLink: String {
        t("Donate (Local Link)", "حمایت ریالی", "本地赞助链接", "Lokale Spende", "Don local")
    }
    public var copyCryptoLabel: String {
        t("Copy Crypto Address", "کپی آدرس کریپتو", "复制加密货币地址", "Krypto-Adresse kopieren", "Copier l'adresse crypto")
    }
    public var copiedToast: String {
        t("Copied!", "کپی شد!", "已复制！", "Kopiert!", "Copié !")
    }
    public var openSupportSheet: String {
        t("View Donation Links", "مشاهده لینک‌های حمایت", "查看赞助方式", "Spendenlinks anzeigen", "Voir les liens de don")
    }
    public var openSourceCredits: String {
        t(
            "Built with SwiftUI & Rust. Bundles `unar` (XADMaster, LGPL-2.1) for RAR/7z extraction.",
            "ساخته‌شده با SwiftUI و Rust. شامل `unar` (XADMaster، لایسنس LGPL-2.1) برای استخراج RAR/7z.",
            "基于 SwiftUI 与 Rust 构建，内置 `unar`（XADMaster，LGPL-2.1）用于解压 RAR/7z。",
            "Erstellt mit SwiftUI & Rust. Enthält `unar` (XADMaster, LGPL-2.1) für RAR/7z.",
            "Conçu avec SwiftUI et Rust. Inclut `unar` (XADMaster, LGPL-2.1) pour RAR/7z."
        )
    }

    // v1.1.0 Additions
    public var refreshLink: String { t("Update Link & Resume", "به‌روزرسانی لینک منقضی", "更新链接并继续", "Link aktualisieren", "Mettre à jour le lien") }
    public var refreshLinkPrompt: String {
        t(
            "Paste the fresh download URL below. Existing partial bytes and segments will be preserved.",
            "لینک جدید دانلود را وارد کنید. حجم دانلودشده قبلی حفظ می‌شود و ادامه پیدا می‌کند.",
            "粘贴新的下载链接，已下载的分段进度将被保留。",
            "Neue Download-URL einfügen. Vorhandene Segmente bleiben erhalten.",
            "Collez la nouvelle URL. La progression actuelle sera conservée."
        )
    }
    public var quickLook: String { t("Quick Look", "پیش‌نمایش سریع", "快速预览", "Übersicht", "Coup d'œil") }
    public var offlineBanner: String {
        t(
            "Offline — downloads paused until connection returns",
            "اینترنت قطع است — پس از اتصال دوباره ادامه می‌یابد",
            "当前离线 — 恢复连接后将自动继续",
            "Offline — Downloads pausiert bis Verbindung besteht",
            "Hors ligne — reprise automatique dès reconnexion"
        )
    }
    public var updateAvailableTitle: String {
        t("New version available", "نسخه جدید آماده دانلود است", "发现新版本", "Neue Version verfügbar", "Nouvelle version disponible")
    }
    public var checkUpdates: String { t("Check for Updates", "بررسی آپدیت", "检查更新", "Nach Updates suchen", "Vérifier les mises à jour") }
    public var upToDate: String { t("Up to date", "به‌روز است", "已是最新版本", "Aktuell", "À jour") }
    public var viewRelease: String { t("Download Update", "دانلود نسخه جدید", "下载更新", "Update laden", "Télécharger") }
    public var proxyLabel: String { t("Proxy (HTTP / SOCKS5)", "پراکسی (HTTP / SOCKS5)", "代理 (HTTP / SOCKS5)", "Proxy (HTTP / SOCKS5)", "Proxy (HTTP / SOCKS5)") }
    public var proxyPlaceholder: String { "socks5://127.0.0.1:10808" }
    public var pagesLabel: String { t("Pages", "تعداد صفحات", "扫描页数", "Seiten", "Pages") }
    public var renameTemplateLabel: String { t("Rename Template", "الگوی تغییر نام", "重命名模板", "Umbenennen", "Renommer") }
    public var renameHint: String { "{index:02}-{name}.{ext}" }
    public var stripTextPlaceholder: String { t("Strip text…", "حذف متن…", "移除文字…", "Text entfernen…", "Supprimer texte…") }
    public var viewList: String { t("List", "لیست", "列表", "Liste", "Liste") }
    public var viewGrid: String { t("Grid", "شبکه‌ای", "网格", "Raster", "Grille") }
    public var schedulerSection: String { t("Scheduler & Power", "زمان‌بندی و صف", "定时与电源", "Zeitplan & Energie", "Planification") }
    public var scheduleEnabled: String { t("Enable download window", "فعال‌سازی بازه زمانی دانلود", "启用定时下载窗口", "Zeitfenster aktivieren", "Activer la plage horaire") }
    public var startTimeLabel: String { t("Start", "شروع", "开始", "Start", "Début") }
    public var stopTimeLabel: String { t("Stop", "توقف", "停止", "Ende", "Fin") }
    public var postQueueLabel: String { t("When queue completes", "پس از اتمام کل صف", "队列完成后", "Nach Abschluss", "À la fin de la file") }
    public var postNone: String { t("Do nothing", "هیچ کاری نکن", "无操作", "Nichts tun", "Ne rien faire") }
    public var postQuit: String { t("Quit LinkHarbor", "بستن LinkHarbor", "退出 LinkHarbor", "LinkHarbor beenden", "Quitter LinkHarbor") }
    public var browserSessionBadge: String { t("Cookies attached", "کوکی سشن متصل شد", "已附加会话 Cookie", "Cookies angehängt", "Cookies joints") }
    public var partsLabel: String { t("parts", "پارت", "分卷", "Teile", "parties") }
    public var directoryIndexBadge: String { t("Directory Index", "دایرکتوری فایل‌ها", "目录索引", "Verzeichnis", "Répertoire") }
    public var extractPart1: String { t("Extract Part 1", "استخراج از پارت ۱", "从第 1 分卷解压", "Ab Teil 1 entpacken", "Extraire depuis partie 1") }
    public var browserExtensionTab: String { t("Browser Extension", "افزونه مرورگر", "浏览器扩展", "Browser-Erweiterung", "Extension navigateur") }
    public var browserExtNote: String {
        t(
            "Load the included `browser-extension/` folder in Chrome, Arc, Brave, Edge, or Firefox to send any page or link to LinkHarbor via `linkharbor://`.",
            "پوشه `browser-extension/` داخل پروژه را در Chrome، Arc، Brave، Edge یا Firefox بارگذاری کنید تا با کلیک راست، لینک‌ها مستقیم از طریق `linkharbor://` به LinkHarbor ارسال شوند.",
            "在 Chrome、Arc、Brave、Edge 或 Firefox 中加载 `browser-extension/` 文件夹，即可通过 `linkharbor://` 右键发送到 LinkHarbor。",
            "Lade den Ordner `browser-extension/` in Chrome, Arc, Brave, Edge oder Firefox, um Links per `linkharbor://` zu senden.",
            "Chargez le dossier `browser-extension/` dans Chrome, Arc, Brave, Edge ou Firefox pour envoyer des liens via `linkharbor://`."
        )
    }
    public var copyExtensionPath: String { t("Reveal Extension Folder", "نمایش پوشه افزونه", "打开扩展文件夹", "Erweiterungsordner öffnen", "Afficher l'extension") }

    // v1.2.0 AI / MCP Integration
    public var tabAI: String { "AI / MCP" }
    public var aiTitle: String { t("Connect AI Agents (MCP)", "اتصال ایجنت‌های هوش مصنوعی (MCP)", "连接 AI 智能体 (MCP)", "KI-Agenten verbinden (MCP)", "Connecter des agents IA (MCP)") }
    public var aiSubtitle: String {
        t(
            "Let Antigravity, Claude Code / Desktop, Codex CLI, or Cursor scan pages, download files, verify SHA-256, and extract archives.",
            "به Antigravity، Claude، Codex و Cursor اجازه دهید صفحات را اسکن، فایل‌ها را دانلود، با SHA-256 بررسی و اکسترکت کنند.",
            "让 Antigravity、Claude、Codex 或 Cursor 直接扫描网页、下载文件、校验 SHA-256 并解压归档。",
            "Ermögliche Antigravity, Claude, Codex oder Cursor direktes Scannen, Laden, Prüfen und Entpacken.",
            "Permettez à Antigravity, Claude, Codex ou Cursor d'analyser, télécharger, vérifier et extraire."
        )
    }
    public var aiBridgeToggle: String { t("Enable live local bridge (127.0.0.1 + Bearer Token)", "فعال‌سازی پل زنده محلی (127.0.0.1 + توکن)", "启用本地实时桥接（127.0.0.1 + 令牌）", "Lokale Live-Bridge aktivieren", "Activer le pont local en direct") }
    public var aiSecurityNote: String {
        t(
            "Local-only loopback with a random 256-bit token. System and hidden directories (~/.ssh, /etc, /System) are blocked.",
            "فقط روی دستگاه محلی با توکن تصادفی ۲۵۶ بیتی. مسیرهای حساس سیستم (~/.ssh، /etc، /System) مسدود هستند.",
            "仅限本机回环并受 256 位随机令牌保护，禁止写入系统与隐藏目录（~/.ssh、/etc）。",
            "Nur lokal mit 256-Bit-Token. System- und versteckte Ordner sind gesperrt.",
            "Local uniquement avec jeton 256 bits. Dossiers système et cachés bloqués."
        )
    }
    public var aiRestartNote: String {
        t("Restart LinkHarbor after toggling the bridge.", "پس از تغییر وضعیت پل، برنامه را دوباره باز کنید.", "切换桥接开关后请重启 LinkHarbor。", "Nach dem Umschalten LinkHarbor neu starten.", "Redémarrez LinkHarbor après modification.")
    }
    public var wizardTitle: String {
        t("Connect AI Assistants", "اتصال دستیارهای هوش مصنوعی", "连接 AI 助手", "KI-Assistenten verbinden", "Connecter vos assistants IA")
    }
    public var wizardSubtitle: String {
        t(
            "Choose which AI harnesses can scan pages, download files, verify SHA-256, and extract archives via LinkHarbor. A .bak backup is saved automatically.",
            "انتخاب کنید کدام ابزارهای هوش مصنوعی با یک کلیک به LinkHarbor متصل شوند تا فایل‌ها را اسکن، دانلود و استخراج کنند (نسخه پشتیبان .bak خودکار ساخته می‌شود).",
            "选择要一键连接到 LinkHarbor 的 AI 工具（修改配置前会自动生成 .bak 备份）。",
            "Wähle per Klick, welche KI-Tools mit LinkHarbor verbunden werden (automatisches .bak-Backup).",
            "Choisissez les outils IA à connecter en un clic à LinkHarbor (sauvegarde .bak automatique)."
        )
    }
    public var connectBtn: String { t("Connect", "اتصال", "连接", "Verbinden", "Connecter") }
    public var disconnectBtn: String { t("Disconnect", "قطع اتصال", "断开", "Trennen", "Déconnecter") }
    public var connectedBadge: String { t("Connected", "متصل شد", "已连接", "Verbunden", "Connecté") }
    public var disconnectedMsg: String { t("Disconnected", "قطع شد", "已断开", "Getrennt", "Déconnecté") }
    public var skipForNow: String { t("Skip for now", "فعلاً رد شدن", "暂不设置", "Später", "Plus tard") }
    public var openWizardBtn: String { t("One-Click Connect Wizard", "اتصال خودکار به هارنس‌ها", "一键连接向导", "Verbindungs-Assistent", "Assistant de connexion") }

    public var debugProToggle: String {
        t("Debug Preview: Simulate Pro License", "پیش‌نمایش توسعه‌دهنده: شبیه‌سازی لایسنس Pro", "调试预览：模拟专业版授权", "Debug-Vorschau: Pro simulieren", "Aperçu Debug : simuler Pro")
    }

    // Menu Bar
    public var openWindow: String { t("Open LinkHarbor", "باز کردن LinkHarbor", "打开 LinkHarbor", "LinkHarbor öffnen", "Ouvrir LinkHarbor") }
    public var quit: String { t("Quit LinkHarbor", "خروج از LinkHarbor", "退出 LinkHarbor", "LinkHarbor beenden", "Quitter LinkHarbor") }
    public var noActiveDownloads: String {
        t("Idle — no active downloads", "آماده — دانلود فعالی وجود ندارد", "空闲 — 暂无进行中任务", "Bereit — keine aktiven Downloads", "Inactif — aucun téléchargement")
    }
    public var addedToQueue: String {
        t("Added to download queue", "به صف دانلود اضافه شد", "已加入下载队列", "Zur Warteschlange hinzugefügt", "Ajouté à la file")
    }
    public var downloadCompletedTitle: String {
        t("Download Completed", "دانلود تکمیل شد", "下载完成", "Download abgeschlossen", "Téléchargement terminé")
    }
    public var historyExportedToast: String {
        t("History exported", "خروجی ذخیره شد", "历史记录已导出", "Verlauf exportiert", "Historique exporté")
    }
    public func addedCountToast(_ n: Int) -> String {
        t(
            "Added \(n) downloads",
            "\(n) مورد به صف اضافه شد",
            "已添加 \(n) 个下载任务",
            "\(n) Downloads hinzugefügt",
            "\(n) téléchargements ajoutés"
        )
    }
    public var shaVerifiedToast: String {
        t("SHA-256 verified", "هش SHA-256 محاسبه شد", "SHA-256 校验完成", "SHA-256 berechnet", "SHA-256 vérifié")
    }

    // Archive Extraction
    public var archiveSection: String {
        t("Archive Extraction", "باز کردن فایل فشرده", "压缩包解压", "Archiv entpacken", "Extraction d'archive")
    }
    public var extractToFolder: String {
        t("Extract to Folder", "استخراج در پوشه", "解压到文件夹", "In Ordner entpacken", "Extraire vers un dossier")
    }
    public var extracting: String {
        t("Extracting…", "در حال استخراج…", "正在解压…", "Wird entpackt…", "Extraction…")
    }
    public var openExtractedFolder: String {
        t("Open Extracted Folder", "باز کردن پوشه استخراج‌شده", "打开解压文件夹", "Entpackten Ordner öffnen", "Ouvrir le dossier extrait")
    }
    public var detectedPasswordLabel: String {
        t("Detected Password Hints", "رمزهای شناسایی‌شده از صفحه", "从页面识别的密码", "Erkannte Passworthinweise", "Mots de passe détectés")
    }
    public var manualPasswordPlaceholder: String {
        t("Manual password (optional)", "رمز دستی (اختیاری)", "手动输入密码（可选）", "Passwort manuell (optional)", "Mot de passe manuel (optionnel)")
    }
    public var passwordNeededMsg: String {
        t(
            "Password required — none of the page hints or saved passwords matched.",
            "این فایل رمز دارد و هیچ‌کدام از رمزهای صفحه یا لیست ذخیره‌شده همخوانی نداشت.",
            "需要密码：页面提示和已保存密码均不匹配。",
            "Passwort erforderlich — kein Hinweis oder gespeichertes Passwort passte.",
            "Mot de passe requis : aucun indice ne correspond."
        )
    }
    public var autoExtractToggle: String {
        t(
            "Auto-extract archives after download",
            "استخراج خودکار فایل‌های فشرده پس از دانلود",
            "下载完成后自动解压压缩包",
            "Archive nach dem Download automatisch entpacken",
            "Extraire automatiquement après téléchargement"
        )
    }
    public var deleteArchiveAfterToggle: String {
        t(
            "Delete original archive after extracting",
            "حذف فایل فشرده اصلی پس از استخراج موفق",
            "解压成功后删除原压缩包",
            "Originalarchiv nach dem Entpacken löschen",
            "Supprimer l'archive après extraction"
        )
    }
    public var savedPasswordsTitle: String {
        t(
            "Saved Archive Passwords (one per line)",
            "لیست رمزهای ذخیره‌شده (در هر خط یک رمز)",
            "已保存的解压密码（每行一个）",
            "Gespeicherte Archiv-Passwörter (eines pro Zeile)",
            "Mots de passe enregistrés (un par ligne)"
        )
    }
    public var archiveEngineNote: String {
        t(
            "ZIP (incl. AES-256) and TAR/TAR.GZ extract natively in-app. Encrypted RAR/7z uses `unar` or `7zz` if installed.",
            "فایل‌های ZIP (شامل AES-256) و TAR/TAR.GZ به‌صورت داخلی استخراج می‌شوند. برای RAR/7z رمزدار در صورت نصب بودن از unar یا 7zz استفاده می‌شود.",
            "ZIP（含 AES-256）与 TAR/TAR.GZ 内置直接解压；加密 RAR/7z 需本机已安装 unar 或 7zz。",
            "ZIP (inkl. AES-256) & TAR/TAR.GZ intern. Verschlüsselte RAR/7z nutzen ggf. unar oder 7zz.",
            "ZIP (AES-256 inclus) et TAR/TAR.GZ intégrés. RAR/7z chiffrés via unar ou 7zz si installé."
        )
    }
    public func extractedSuccessToast(_ count: Int, _ usedPassword: String?) -> String {
        if let pw = usedPassword, !pw.isEmpty {
            return t(
                "Extracted \(count) files (password: \(pw))",
                "\(count) فایل استخراج شد (رمز: \(pw))",
                "已解压 \(count) 个文件（密码：\(pw)）",
                "\(count) Dateien entpackt (Passwort: \(pw))",
                "\(count) fichiers extraits (mdp : \(pw))"
            )
        }
        return t(
            "Extracted \(count) files",
            "\(count) فایل استخراج شد",
            "已解压 \(count) 个文件",
            "\(count) Dateien entpackt",
            "\(count) fichiers extraits"
        )
    }
    public var extractShort: String {
        t("Extract", "استخراج", "解压", "Entpacken", "Extraire")
    }
}
