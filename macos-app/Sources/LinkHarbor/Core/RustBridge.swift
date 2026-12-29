import CLinkHarborCore
import Foundation

public enum RustEngineError: LocalizedError {
    case initializationFailed
    case engineClosed
    case invalidJSON
    case remote(String)

    public var errorDescription: String? {
        switch self {
        case .initializationFailed:
            return "Could not initialize LinkHarbor Rust engine."
        case .engineClosed:
            return "Download engine is unavailable."
        case .invalidJSON:
            return "Unexpected response from download engine."
        case .remote(let msg):
            return msg
        }
    }
}

public final class RustBridge: @unchecked Sendable {
    private let lock = NSLock()
    private var handle: OpaquePointer?
    private let encoder = JSONEncoder()
    private let decoder = JSONDecoder()

    public init(stateDirectory: URL, initialConfig: EngineConfig) throws {
        try FileManager.default.createDirectory(at: stateDirectory, withIntermediateDirectories: true)
        let configData = try encoder.encode(initialConfig)
        let configJSON = String(data: configData, encoding: .utf8) ?? "{}"

        let ptr = stateDirectory.path.withCString { dirPtr in
            configJSON.withCString { cfgPtr in
                lh_engine_new(dirPtr, cfgPtr)
            }
        }
        guard let ptr else {
            throw RustEngineError.initializationFailed
        }
        self.handle = ptr
    }

    deinit {
        shutdown()
    }

    public func shutdown() {
        lock.lock()
        guard let h = handle else {
            lock.unlock()
            return
        }
        handle = nil
        lock.unlock()
        lh_engine_free(h)
    }

    private func withHandle<T: Decodable>(_ body: (OpaquePointer) -> UnsafeMutablePointer<CChar>?) throws -> T {
        lock.lock()
        guard let h = handle else {
            lock.unlock()
            throw RustEngineError.engineClosed
        }
        lock.unlock()

        guard let rawPtr = body(h) else {
            throw RustEngineError.invalidJSON
        }
        defer { lh_string_free(rawPtr) }
        let jsonString = String(cString: rawPtr)
        guard let data = jsonString.data(using: .utf8) else {
            throw RustEngineError.invalidJSON
        }
        let decoded = try decoder.decode(FfiResponse<T>.self, from: data)
        if decoded.ok, let value = decoded.data {
            return value
        }
        throw RustEngineError.remote(decoded.error ?? "Unknown engine error")
    }

    public func scanPage(url: String, options: ScanOptions) throws -> ScanResult {
        let optsJSON = String(data: try encoder.encode(options), encoding: .utf8) ?? "{}"
        return try withHandle { h in
            url.withCString { uPtr in
                optsJSON.withCString { oPtr in
                    lh_scan_page(h, uPtr, oPtr)
                }
            }
        }
    }

    public func probeLinks(urls: [String]) throws -> [ProbeInfo] {
        let json = String(data: try encoder.encode(urls), encoding: .utf8) ?? "[]"
        return try withHandle { h in
            json.withCString { ptr in
                lh_probe_links(h, ptr)
            }
        }
    }

    public func enqueue(_ request: EnqueueRequest) throws -> [DownloadItem] {
        let json = String(data: try encoder.encode(request), encoding: .utf8) ?? "{}"
        return try withHandle { h in
            json.withCString { ptr in
                lh_enqueue_downloads(h, ptr)
            }
        }
    }

    public func snapshot() throws -> EngineSnapshot {
        try withHandle { h in lh_snapshot(h) }
    }

    @discardableResult
    public func pause(id: String) throws -> Bool {
        try withHandle { h in id.withCString { lh_pause_download(h, $0) } }
    }

    @discardableResult
    public func resume(id: String) throws -> Bool {
        try withHandle { h in id.withCString { lh_resume_download(h, $0) } }
    }

    @discardableResult
    public func retry(id: String) throws -> Bool {
        try withHandle { h in id.withCString { lh_retry_download(h, $0) } }
    }

    @discardableResult
    public func cancel(id: String, deletePartial: Bool = true) throws -> Bool {
        try withHandle { h in id.withCString { lh_cancel_download(h, $0, deletePartial) } }
    }

    @discardableResult
    public func remove(id: String, deleteFile: Bool) throws -> Bool {
        try withHandle { h in id.withCString { lh_remove_download(h, $0, deleteFile) } }
    }

    @discardableResult
    public func pauseAll() throws -> Int {
        try withHandle { h in lh_pause_all(h) }
    }

    @discardableResult
    public func resumeAll() throws -> Int {
        try withHandle { h in lh_resume_all(h) }
    }

    @discardableResult
    public func clearCompleted() throws -> Int {
        try withHandle { h in lh_clear_completed(h) }
    }

    public func verifySHA256(id: String) throws -> String {
        try withHandle { h in id.withCString { lh_verify_sha256(h, $0) } }
    }

    public func extractArchive(_ request: ExtractRequest) throws -> ExtractResult {
        let json = String(data: try encoder.encode(request), encoding: .utf8) ?? "{}"
        return try withHandle { h in
            json.withCString { lh_extract_archive(h, $0) }
        }
    }

    @discardableResult
    public func refreshDownloadURL(id: String, newURL: String, cookies: String? = nil) throws -> Bool {
        try withHandle { h in
            id.withCString { idPtr in
                newURL.withCString { urlPtr in
                    if let c = cookies, !c.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                        return c.withCString { cPtr in lh_refresh_download_url(h, idPtr, urlPtr, cPtr) }
                    } else {
                        return lh_refresh_download_url(h, idPtr, urlPtr, nil)
                    }
                }
            }
        }
    }

    @discardableResult
    public func updateConfig(_ config: EngineConfig) throws -> EngineConfig {
        let json = String(data: try encoder.encode(config), encoding: .utf8) ?? "{}"
        return try withHandle { h in
            json.withCString { lh_update_config(h, $0) }
        }
    }

    public func exportHistory(format: String) throws -> String {
        try withHandle { h in
            format.withCString { lh_export_history(h, $0) }
        }
    }

    public static func isHTTPURL(_ candidate: String) -> Bool {
        candidate.withCString { lh_is_http_url($0) }
    }

    public func listHfModelFiles(repo: String, mirror: String?, token: String?) throws -> HfModelInfo {
        var payload: [String: String] = ["repo": repo]
        if let m = mirror, !m.isEmpty { payload["mirror"] = m }
        if let t = token, !t.isEmpty { payload["token"] = t }
        let json = String(data: try JSONSerialization.data(withJSONObject: payload), encoding: .utf8) ?? "{}"
        return try withHandle { h in
            json.withCString { lh_hf_list_files(h, $0) }
        }
    }

    public static func parseTorrent(source: String) throws -> TorrentMetadata {
        guard let rawPtr = source.withCString({ lh_parse_torrent($0) }) else {
            throw RustEngineError.invalidJSON
        }
        defer { lh_string_free(rawPtr) }
        let data = Data(String(cString: rawPtr).utf8)
        let decoded = try JSONDecoder().decode(FfiResponse<TorrentMetadata>.self, from: data)
        if decoded.ok, let val = decoded.data { return val }
        throw RustEngineError.remote(decoded.error ?? "Could not parse torrent")
    }

    public func enqueueTorrent(source: String, destinationDir: String?) throws -> DownloadItem {
        var payload: [String: String] = ["source": source]
        if let d = destinationDir, !d.isEmpty { payload["destination_dir"] = d }
        let json = String(data: try JSONSerialization.data(withJSONObject: payload), encoding: .utf8) ?? "{}"
        return try withHandle { h in
            json.withCString { lh_enqueue_torrent(h, $0) }
        }
    }

    public static func probeMedia(url: String) throws -> MediaProbeResult {
        guard let rawPtr = url.withCString({ lh_probe_media($0) }) else {
            throw RustEngineError.invalidJSON
        }
        defer { lh_string_free(rawPtr) }
        let data = Data(String(cString: rawPtr).utf8)
        let decoded = try JSONDecoder().decode(FfiResponse<MediaProbeResult>.self, from: data)
        if decoded.ok, let val = decoded.data { return val }
        throw RustEngineError.remote(decoded.error ?? "Could not probe video URL")
    }

    public func enqueueMedia(url: String, title: String?, formatID: String?, audioOnly: Bool, destinationDir: String?) throws -> DownloadItem {
        var payload: [String: Any] = ["url": url, "audio_only": audioOnly]
        if let t = title, !t.isEmpty { payload["title"] = t }
        if let f = formatID, !f.isEmpty { payload["format_id"] = f }
        if let d = destinationDir, !d.isEmpty { payload["destination_dir"] = d }
        let json = String(data: try JSONSerialization.data(withJSONObject: payload), encoding: .utf8) ?? "{}"
        return try withHandle { h in
            json.withCString { lh_enqueue_media(h, $0) }
        }
    }

    public static func toolStatus() -> OptionalToolStatus {
        guard let rawPtr = lh_tool_status() else {
            return OptionalToolStatus(aria2c: false, ytdlp: false)
        }
        defer { lh_string_free(rawPtr) }
        let data = Data(String(cString: rawPtr).utf8)
        return (try? JSONDecoder().decode(FfiResponse<OptionalToolStatus>.self, from: data))?.data
            ?? OptionalToolStatus(aria2c: false, ytdlp: false)
    }
}

public struct OptionalToolStatus: Codable, Sendable {
    public let aria2c: Bool
    public let ytdlp: Bool
}

public struct HfModelFile: Codable, Identifiable, Sendable {
    public var id: String { path }
    public let path: String
    public let filename: String
    public let size_bytes: UInt64
    public let sha256: String?
    public let download_url: String
    public let is_gguf: Bool
    public let is_safetensors: Bool
    public let quant_label: String?
}

public struct HfModelInfo: Codable, Sendable {
    public let repo_id: String
    public let revision: String
    public let host: String
    public let files: [HfModelFile]
}

public struct TorrentFileEntry: Codable, Identifiable, Sendable {
    public var id: String { path }
    public let path: String
    public let size_bytes: UInt64
}

public struct TorrentMetadata: Codable, Sendable {
    public let name: String
    public let info_hash: String?
    public let total_bytes: UInt64
    public let trackers: [String]
    public let files: [TorrentFileEntry]
    public let is_magnet: Bool
    public let aria2c_available: Bool
    public let aria2c_path: String?
}

public struct MediaFormat: Codable, Identifiable, Sendable {
    public var id: String { format_id }
    public let format_id: String
    public let ext: String
    public let resolution: String
    public let filesize_bytes: UInt64?
    public let has_video: Bool
    public let has_audio: Bool
}

public struct MediaProbeResult: Codable, Sendable {
    public let url: String
    public let title: String
    public let duration_secs: UInt64?
    public let thumbnail: String?
    public let formats: [MediaFormat]
    public let ytdlp_available: Bool
    public let ytdlp_path: String?
}
