import Foundation

public enum FileCategory: String, Codable, CaseIterable, Identifiable, Sendable {
    case videos
    case audio
    case images
    case documents
    case archives
    case software
    case code
    case other

    public var id: String { rawValue }

    public var symbolName: String {
        switch self {
        case .videos: return "film.fill"
        case .audio: return "waveform"
        case .images: return "photo.fill"
        case .documents: return "doc.text.fill"
        case .archives: return "archivebox.fill"
        case .software: return "shippingbox.fill"
        case .code: return "chevron.left.forwardslash.chevron.right"
        case .other: return "doc.fill"
        }
    }
}

public enum DownloadStatus: String, Codable, CaseIterable, Sendable {
    case queued
    case connecting
    case downloading
    case paused
    case completed
    case failed
    case canceled

    public var isActive: Bool {
        self == .connecting || self == .downloading
    }
}

public struct SegmentProgress: Codable, Identifiable, Hashable, Sendable {
    public let index: Int
    public let start: UInt64
    public let end: UInt64
    public let downloaded: UInt64
    public let completed: Bool

    public var id: Int { index }

    public var length: UInt64 {
        end >= start ? (end - start + 1) : 1
    }

    public var fraction: Double {
        if completed { return 1.0 }
        return min(1.0, max(0.0, Double(downloaded) / Double(length)))
    }
}

public struct DownloadItem: Codable, Identifiable, Hashable, Sendable {
    public let id: String
    public let url: String
    public let final_url: String?
    public let source_page: String?
    public let filename: String
    public let save_path: String
    public let part_path: String
    public let category: FileCategory
    public let content_type: String?
    public let status: DownloadStatus
    public let total_bytes: UInt64?
    public let downloaded_bytes: UInt64
    public let speed_bps: Double
    public let eta_seconds: Double?
    public let accepts_ranges: Bool
    public let segments: [SegmentProgress]
    public let error_message: String?
    public let retries: UInt32
    public let sha256: String?
    public let password_hints: [String]?
    public let extracted_path: String?
    public let cookies: String?
    public let referer: String?
    public let expected_sha256: String?
    public let source_label: String?
    public let created_at: String
    public let completed_at: String?

    /// Returns `(groupStem, partNumber)` for split archives like `Archive.part01.rar` or `file.7z.002`.
    public var multipartInfo: (stem: String, part: Int)? {
        let lower = filename.lowercased()
        if let range = lower.range(of: ".part", options: .backwards) {
            let rest = lower[range.upperBound...]
            if let dot = rest.firstIndex(of: ".") {
                let num = rest[..<dot]
                let ext = rest[rest.index(after: dot)...]
                if ["rar", "zip", "7z"].contains(String(ext)), !num.isEmpty, num.allSatisfy(\.isNumber), let n = Int(num) {
                    let stem = String(filename[..<filename.index(filename.startIndex, offsetBy: lower.distance(from: lower.startIndex, to: range.lowerBound))])
                    return (stem, n)
                }
            }
        }
        if let dot = filename.lastIndex(of: ".") {
            let ext = filename[filename.index(after: dot)...]
            if ext.count == 3 && ext.allSatisfy(\.isNumber), let n = Int(ext), n >= 1 {
                return (String(filename[..<dot]), n)
            }
        }
        return nil
    }

    public var isExtractableArchive: Bool {
        let lower = filename.lowercased()
        if let range = lower.range(of: ".part", options: .backwards) {
            let rest = lower[range.upperBound...]
            if rest.hasSuffix(".rar") {
                let num = rest.dropLast(4)
                if !num.isEmpty && num.allSatisfy(\.isNumber) {
                    return (Int(num) ?? 0) <= 1
                }
            }
        }
        return [".zip", ".rar", ".7z", ".tar", ".tar.gz", ".tgz", ".tar.bz2", ".tbz2", ".tar.xz", ".txz", ".001"]
            .contains(where: { lower.hasSuffix($0) })
    }

    public var progressFraction: Double {
        if status == .completed { return 1.0 }
        guard let total = total_bytes, total > 0 else { return 0.0 }
        return min(1.0, max(0.0, Double(downloaded_bytes) / Double(total)))
    }

    public var hostName: String {
        URL(string: final_url ?? url)?.host ?? ""
    }
}

public struct ScannedLink: Codable, Identifiable, Hashable, Sendable {
    public var id: String { url }
    public let url: String
    public var filename: String
    public let extensionName: String?
    public var category: FileCategory
    public let link_text: String?
    public let source_kind: String
    public var size_bytes: UInt64?
    public var content_type: String?
    public var accepts_ranges: Bool?
    public let is_duplicate: Bool
    public let is_asset_like: Bool
    public let from_target_section: Bool?

    enum CodingKeys: String, CodingKey {
        case url
        case filename
        case extensionName = "extension"
        case category
        case link_text
        case source_kind
        case size_bytes
        case content_type
        case accepts_ranges
        case is_duplicate
        case is_asset_like
        case from_target_section
    }

    public var hostName: String {
        URL(string: url)?.host ?? ""
    }
}

public struct ScanOptions: Codable, Sendable {
    public var include_page_assets: Bool
    public var include_images: Bool
    public var deduplicate: Bool
    public var raw_html: String?
    public var regex_filter: String?
    public var categories: [FileCategory]?
    public var user_agent: String?
    public var timeout_seconds: UInt64?
    public var max_pages: Int?
    public var cookies: String?
    public var referer: String?

    public init(
        include_page_assets: Bool = false,
        include_images: Bool = false,
        deduplicate: Bool = true,
        raw_html: String? = nil,
        regex_filter: String? = nil,
        categories: [FileCategory]? = nil,
        user_agent: String? = nil,
        timeout_seconds: UInt64? = 25,
        max_pages: Int? = 1,
        cookies: String? = nil,
        referer: String? = nil
    ) {
        self.include_page_assets = include_page_assets
        self.include_images = include_images
        self.deduplicate = deduplicate
        self.raw_html = raw_html
        self.regex_filter = regex_filter
        self.categories = categories
        self.user_agent = user_agent
        self.timeout_seconds = timeout_seconds
        self.max_pages = max_pages
        self.cookies = cookies
        self.referer = referer
    }
}

public struct ScanResult: Codable, Sendable {
    public let source_url: String
    public let page_title: String?
    public let total_found: Int
    public let links: [ScannedLink]
    public let warnings: [String]
    public let requires_browser: Bool?
    public let gate_reason: String?
    public let target_fragment: String?
    public let detected_passwords: [String]?
    public let pages_scanned: Int?
    public let is_directory_index: Bool?
}

public struct ProbeInfo: Codable, Sendable {
    public let url: String
    public let final_url: String?
    public let filename: String?
    public let content_type: String?
    public let total_bytes: UInt64?
    public let accepts_ranges: Bool
    public let status_code: UInt16?
    public let reachable: Bool
    public let error: String?
}

public struct EngineConfig: Codable, Equatable, Sendable {
    public var default_download_dir: String
    public var max_concurrent_downloads: Int
    public var segments_per_download: Int
    public var speed_limit_bps: UInt64
    public var auto_categorize_folders: Bool
    public var max_retries: UInt32
    public var user_agent: String
    public var verify_checksum_on_complete: Bool
    public var start_immediately: Bool
    public var auto_extract_archives: Bool?
    public var delete_archive_after_extract: Bool?
    public var default_extract_dir: String?
    public var saved_passwords: [String]?
    public var proxy_url: String?
    public var ai_bridge_enabled: Bool?
    public var ai_bridge_port: Int?
    public var ai_bridge_token: String?

    public static func defaultConfig(downloadDir: String) -> EngineConfig {
        EngineConfig(
            default_download_dir: downloadDir,
            max_concurrent_downloads: 3,
            segments_per_download: 4,
            speed_limit_bps: 0,
            auto_categorize_folders: true,
            max_retries: 3,
            user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) LinkHarbor/1.2",
            verify_checksum_on_complete: true,
            start_immediately: true,
            auto_extract_archives: false,
            delete_archive_after_extract: false,
            default_extract_dir: nil,
            saved_passwords: [],
            proxy_url: nil,
            ai_bridge_enabled: true,
            ai_bridge_port: 47621,
            ai_bridge_token: nil
        )
    }
}

public struct EnqueueItemInput: Codable, Sendable {
    public let url: String
    public let filename: String?
    public let source_page: String?
    public let category: FileCategory?
    public let expected_size: UInt64?
    public let content_type: String?
    public let password_hints: [String]?
    public let cookies: String?
    public let referer: String?
    public let custom_headers: [String: String]?
    public let expected_sha256: String?
    public let source_label: String?

    public init(
        url: String,
        filename: String? = nil,
        source_page: String? = nil,
        category: FileCategory? = nil,
        expected_size: UInt64? = nil,
        content_type: String? = nil,
        password_hints: [String]? = nil,
        cookies: String? = nil,
        referer: String? = nil,
        custom_headers: [String: String]? = nil,
        expected_sha256: String? = nil,
        source_label: String? = nil
    ) {
        self.url = url
        self.filename = filename
        self.source_page = source_page
        self.category = category
        self.expected_size = expected_size
        self.content_type = content_type
        self.password_hints = password_hints
        self.cookies = cookies
        self.referer = referer
        self.custom_headers = custom_headers
        self.expected_sha256 = expected_sha256
        self.source_label = source_label
    }
}

public struct ExtractRequest: Codable, Sendable {
    public let id: String
    public let destination_dir: String?
    public let password: String?
    public let delete_after: Bool?
}

public struct ExtractResult: Codable, Sendable {
    public let success: Bool
    public let extracted_path: String?
    public let files_count: Int
    public let used_password: String?
    public let needs_password: Bool
    public let tool_required: String?
    public let message: String?
}

public struct EnqueueRequest: Codable, Sendable {
    public let items: [EnqueueItemInput]
    public let destination_dir: String?
    public let start_paused: Bool
    public let auto_categorize: Bool?
}

public struct EngineSnapshot: Codable, Sendable {
    public let items: [DownloadItem]
    public let global_speed_bps: Double
    public let active_count: Int
    public let queued_count: Int
    public let paused_count: Int
    public let completed_count: Int
    public let failed_count: Int
    public let total_downloaded_bytes: UInt64
    public let config: EngineConfig

    public static let empty = EngineSnapshot(
        items: [],
        global_speed_bps: 0,
        active_count: 0,
        queued_count: 0,
        paused_count: 0,
        completed_count: 0,
        failed_count: 0,
        total_downloaded_bytes: 0,
        config: .defaultConfig(downloadDir: "")
    )
}

public struct FfiResponse<T: Decodable>: Decodable {
    public let ok: Bool
    public let data: T?
    public let error: String?
}

public enum SidebarFilter: Hashable, Identifiable {
    case all
    case active
    case queued
    case paused
    case completed
    case failed
    case category(FileCategory)

    public var id: String {
        switch self {
        case .all: return "all"
        case .active: return "active"
        case .queued: return "queued"
        case .paused: return "paused"
        case .completed: return "completed"
        case .failed: return "failed"
        case .category(let cat): return "cat_\(cat.rawValue)"
        }
    }
}

public enum PostQueueAction: String, CaseIterable, Identifiable, Codable {
    case none
    case quitApp

    public var id: String { rawValue }
}

public enum ByteFormat {
    /// Uses clean Latin digits (`97.4 MB`) when UI language is non-Persian so macOS Persian system locale
    /// doesn't leak Persian numerals into English/German/French/Chinese views.
    public static func bytes(_ count: UInt64, persianDigits: Bool = false) -> String {
        let clamped = Double(count)
        let units = ["B", "KB", "MB", "GB", "TB"]
        var value = clamped
        var idx = 0
        while value >= 1000.0 && idx < units.count - 1 {
            value /= 1000.0
            idx += 1
        }
        let formatted: String
        if idx == 0 {
            formatted = "\(Int(value)) B"
        } else {
            formatted = String(format: value >= 100 ? "%.0f %@" : "%.1f %@", value, units[idx])
        }
        if persianDigits {
            let map: [Character: Character] = ["0": "۰", "1": "۱", "2": "۲", "3": "۳", "4": "۴", "5": "۵", "6": "۶", "7": "۷", "8": "۸", "9": "۹"]
            return String(formatted.map { map[$0] ?? $0 })
        }
        return formatted
    }

    public static func speed(_ bps: Double, persianDigits: Bool = false) -> String {
        guard bps > 1 else { return persianDigits ? "۰ KB/s" : "0 KB/s" }
        return "\(bytes(UInt64(bps), persianDigits: persianDigits))/s"
    }

    public static func eta(_ seconds: Double?) -> String {
        guard let s = seconds, s.isFinite, s >= 0 else { return "—" }
        let total = Int(s.rounded())
        if total == 0 { return "0s" }
        let h = total / 3600
        let m = (total % 3600) / 60
        let sec = total % 60
        if h > 0 { return String(format: "%dh %02dm", h, m) }
        if m > 0 { return String(format: "%dm %02ds", m, sec) }
        return "\(sec)s"
    }
}
