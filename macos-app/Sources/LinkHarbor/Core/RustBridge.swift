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
}
