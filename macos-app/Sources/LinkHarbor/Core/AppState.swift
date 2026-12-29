import AppKit
import Combine
import Foundation
import SwiftUI
import UserNotifications

@MainActor
public final class AppState: ObservableObject {
    @Published public var snapshot: EngineSnapshot = .empty
    @Published public var selectedFilter: SidebarFilter = .all
    @Published public var selectedDownloadID: String?
    @Published public var searchText: String = ""
    @Published public var showInspector: Bool = true
    @Published public var showScannerSheet: Bool = false
    @Published public var showPaywallSheet: Bool = false
    @Published public var showAIOnboardingSheet: Bool = false
    @Published public var showToolsSheet: Bool = false
    @Published public var refreshLinkTarget: DownloadItem?
    @Published public var scannerInitialURL: String = ""
    @Published public var speedHistory: [Double] = Array(repeating: 0, count: 40)
    @Published public var toastMessage: String?
    @Published public var errorAlertMessage: String?
    @Published public var extractingIDs: Set<String> = []
    @Published public var extractResults: [String: ExtractResult] = [:]

    // Scheduler & post-queue preferences
    @Published public var scheduleEnabled: Bool {
        didSet { UserDefaults.standard.set(scheduleEnabled, forKey: "lh.sched.enabled") }
    }
    @Published public var scheduleStartHour: Int {
        didSet { UserDefaults.standard.set(scheduleStartHour, forKey: "lh.sched.startHour") }
    }
    @Published public var scheduleStopHour: Int {
        didSet { UserDefaults.standard.set(scheduleStopHour, forKey: "lh.sched.stopHour") }
    }
    @Published public var postQueueAction: PostQueueAction {
        didSet { UserDefaults.standard.set(postQueueAction.rawValue, forKey: "lh.postQueueAction") }
    }

    // Preferences persisted in UserDefaults
    @Published public var language: AppLanguage {
        didSet { UserDefaults.standard.set(language.rawValue, forKey: "lh.language") }
    }
    @Published public var appearanceMode: AppearanceMode {
        didSet {
            UserDefaults.standard.set(appearanceMode.rawValue, forKey: "lh.appearance")
            appearanceMode.applyToApp()
        }
    }
    @Published public var accentTheme: AccentTheme {
        didSet { UserDefaults.standard.set(accentTheme.rawValue, forKey: "lh.accentTheme") }
    }
    @Published public var compactRows: Bool {
        didSet { UserDefaults.standard.set(compactRows, forKey: "lh.compactRows") }
    }
    @Published public var clipboardMonitorEnabled: Bool {
        didSet {
            UserDefaults.standard.set(clipboardMonitorEnabled, forKey: "lh.clipboardMonitor")
            clipboardWatcher.isEnabled = clipboardMonitorEnabled
        }
    }
    @Published public var notificationsEnabled: Bool {
        didSet { UserDefaults.standard.set(notificationsEnabled, forKey: "lh.notifications") }
    }

    public let bookmarkManager = BookmarkManager()
    public let clipboardWatcher = ClipboardWatcher()
    public let storeManager = StoreManager()
    public let networkMonitor = NetworkMonitor()
    public let updateChecker = UpdateChecker()
    public let harnessConnector = HarnessConnector()

    private var bridge: RustBridge?
    private var pollTimer: Timer?
    private var scheduleTimer: Timer?
    private var previousStatuses: [String: DownloadStatus] = [:]
    private var pausedByOfflineIDs: Set<String> = []
    private var lastScheduleActive: Bool?
    private var hadActiveDownloads = false
    private var cancellables = Set<AnyCancellable>()

    public var strings: L10n { L10n(language) }

    public var filteredItems: [DownloadItem] {
        snapshot.items.filter { item in
            let matchesFilter: Bool
            switch selectedFilter {
            case .all: matchesFilter = true
            case .active: matchesFilter = item.status.isActive
            case .queued: matchesFilter = item.status == .queued
            case .paused: matchesFilter = item.status == .paused
            case .completed: matchesFilter = item.status == .completed
            case .failed: matchesFilter = item.status == .failed || item.status == .canceled
            case .category(let cat): matchesFilter = item.category == cat
            }
            guard matchesFilter else { return false }
            let q = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if q.isEmpty { return true }
            return item.filename.lowercased().contains(q)
                || item.url.lowercased().contains(q)
                || item.hostName.lowercased().contains(q)
        }
    }

    public var selectedItem: DownloadItem? {
        guard let id = selectedDownloadID else { return nil }
        return snapshot.items.first(where: { $0.id == id })
    }

    public init() {
        self.language = AppLanguage(rawValue: UserDefaults.standard.string(forKey: "lh.language") ?? "") ?? .system
        self.appearanceMode = AppearanceMode(rawValue: UserDefaults.standard.string(forKey: "lh.appearance") ?? "") ?? .system
        self.accentTheme = AccentTheme(rawValue: UserDefaults.standard.string(forKey: "lh.accentTheme") ?? "") ?? .persianTeal
        self.compactRows = UserDefaults.standard.bool(forKey: "lh.compactRows")
        let clipDefault = UserDefaults.standard.object(forKey: "lh.clipboardMonitor") as? Bool ?? true
        self.clipboardMonitorEnabled = clipDefault
        let notifDefault = UserDefaults.standard.object(forKey: "lh.notifications") as? Bool ?? true
        self.notificationsEnabled = notifDefault
        self.scheduleEnabled = UserDefaults.standard.bool(forKey: "lh.sched.enabled")
        let sH = UserDefaults.standard.object(forKey: "lh.sched.startHour") as? Int ?? 2
        self.scheduleStartHour = sH
        let eH = UserDefaults.standard.object(forKey: "lh.sched.stopHour") as? Int ?? 7
        self.scheduleStopHour = eH
        self.postQueueAction = PostQueueAction(rawValue: UserDefaults.standard.string(forKey: "lh.postQueueAction") ?? "") ?? .none

        self.clipboardWatcher.isEnabled = clipDefault
        self.clipboardWatcher.start()
        self.appearanceMode.applyToApp()

        // Forward nested observable updates cleanly to SwiftUI views
        clipboardWatcher.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        storeManager.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        bookmarkManager.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        networkMonitor.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        updateChecker.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        harnessConnector.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)

        networkMonitor.onStatusChange = { [weak self] online in
            self?.handleNetworkChange(isOnline: online)
        }

        initializeEngine()
        startPolling()
        startScheduleLoop()
        registerNotificationCategories()
        requestNotificationPermissionIfNeeded()
        applyWindowLayoutDirection()

        // Show one-click AI Harness connection wizard on first launch
        if !UserDefaults.standard.bool(forKey: "lh.aiOnboardingShown") {
            Task {
                try? await Task.sleep(nanoseconds: 700_000_000)
                self.showAIOnboardingSheet = true
            }
        }

        // Quietly check GitHub Releases for newer version shortly after launch
        Task {
            try? await Task.sleep(nanoseconds: 3_000_000_000)
            await self.updateChecker.check(silent: true)
        }
    }

    public func applyWindowLayoutDirection() {
        let dir: NSUserInterfaceLayoutDirection = strings.isRTL ? .rightToLeft : .leftToRight
        for w in NSApp?.windows ?? [] {
            w.contentView?.userInterfaceLayoutDirection = dir
        }
    }

    private func handleNetworkChange(isOnline: Bool) {
        if !isOnline {
            let activeIDs = snapshot.items.filter { $0.status.isActive }.map(\.id)
            pausedByOfflineIDs = Set(activeIDs)
            for id in activeIDs { pause(id: id) }
        } else if !pausedByOfflineIDs.isEmpty {
            let toResume = pausedByOfflineIDs
            pausedByOfflineIDs.removeAll()
            for id in toResume { resume(id: id) }
        }
    }

    private func startScheduleLoop() {
        scheduleTimer?.invalidate()
        scheduleTimer = Timer.scheduledTimer(withTimeInterval: 30, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.evaluateScheduleWindow() }
        }
    }

    private func evaluateScheduleWindow() {
        guard scheduleEnabled else {
            lastScheduleActive = nil
            return
        }
        let hour = Calendar.current.component(.hour, from: Date())
        let inWindow: Bool
        if scheduleStartHour <= scheduleStopHour {
            inWindow = hour >= scheduleStartHour && hour < scheduleStopHour
        } else {
            // Overnight window e.g. 22:00 -> 07:00
            inWindow = hour >= scheduleStartHour || hour < scheduleStopHour
        }
        if lastScheduleActive != inWindow {
            lastScheduleActive = inWindow
            if inWindow {
                resumeAll()
            } else {
                pauseAll()
            }
        }
    }

    private func initializeEngine() {
        let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?
            .appendingPathComponent("LinkHarbor", isDirectory: true)
            ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".linkharbor", isDirectory: true)

        var config = EngineConfig.defaultConfig(downloadDir: bookmarkManager.folderURL.path)
        config.max_concurrent_downloads = min(config.max_concurrent_downloads, storeManager.maxAllowedConcurrent)
        config.segments_per_download = min(config.segments_per_download, storeManager.maxAllowedSegments)

        do {
            let engine = try RustBridge(stateDirectory: appSupport, initialConfig: config)
            self.bridge = engine
            refreshSnapshotNow()
        } catch {
            self.errorAlertMessage = error.localizedDescription
        }
    }

    public func shutdown() {
        pollTimer?.invalidate()
        pollTimer = nil
        scheduleTimer?.invalidate()
        scheduleTimer = nil
        clipboardWatcher.stop()
        bridge?.shutdown()
    }

    private func startPolling() {
        pollTimer?.invalidate()
        pollTimer = Timer.scheduledTimer(withTimeInterval: 0.35, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.refreshSnapshotNow()
            }
        }
    }

    public func refreshSnapshotNow() {
        guard let bridge else { return }
        Task.detached(priority: .utility) {
            guard let snap = try? bridge.snapshot() else { return }
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.detectCompletions(newItems: snap.items)
                self.snapshot = snap
                self.speedHistory.append(snap.global_speed_bps)
                if self.speedHistory.count > 40 {
                    self.speedHistory.removeFirst(self.speedHistory.count - 40)
                }
            }
        }
    }

    private func detectCompletions(newItems: [DownloadItem]) {
        for item in newItems {
            let prev = previousStatuses[item.id]
            if prev != .completed && item.status == .completed && prev != nil {
                sendCompletionNotification(for: item)
            }
            previousStatuses[item.id] = item.status
        }
        let anyBusy = newItems.contains { $0.status.isActive || $0.status == .queued }
        if hadActiveDownloads && !anyBusy && postQueueAction == .quitApp {
            hadActiveDownloads = false
            Task {
                try? await Task.sleep(nanoseconds: 1_500_000_000)
                await MainActor.run {
                    self.shutdown()
                    NSApp.terminate(nil)
                }
            }
        }
        if anyBusy { hadActiveDownloads = true }
    }

    private func registerNotificationCategories() {
        guard Bundle.main.bundleIdentifier != nil else { return }
        let openAction = UNNotificationAction(identifier: "OPEN_FILE", title: strings.openFile, options: [.foreground])
        let revealAction = UNNotificationAction(identifier: "REVEAL_FINDER", title: strings.revealInFinder, options: [.foreground])
        let extractAction = UNNotificationAction(identifier: "EXTRACT_ARCHIVE", title: strings.extractShort, options: [.foreground])
        let cat = UNNotificationCategory(
            identifier: "LH_DOWNLOAD_DONE",
            actions: [openAction, revealAction, extractAction],
            intentIdentifiers: [],
            options: []
        )
        UNUserNotificationCenter.current().setNotificationCategories([cat])
    }

    private func requestNotificationPermissionIfNeeded() {
        guard Bundle.main.bundleIdentifier != nil else { return }
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) { _, _ in }
    }

    private func sendCompletionNotification(for item: DownloadItem) {
        guard notificationsEnabled, Bundle.main.bundleIdentifier != nil else { return }
        let content = UNMutableNotificationContent()
        content.title = strings.downloadCompletedTitle
        content.body = item.filename
        content.sound = .default
        content.categoryIdentifier = "LH_DOWNLOAD_DONE"
        content.userInfo = ["download_id": item.id]
        let req = UNNotificationRequest(identifier: "lh-\(item.id)", content: content, trigger: nil)
        UNUserNotificationCenter.current().add(req)
    }

    public func handleNotificationAction(actionID: String, downloadID: String) {
        guard let item = snapshot.items.first(where: { $0.id == downloadID }) else { return }
        switch actionID {
        case "OPEN_FILE": openFile(item)
        case "REVEAL_FINDER": revealInFinder(item)
        case "EXTRACT_ARCHIVE":
            if item.isExtractableArchive { extractArchive(id: item.id) }
            else { revealInFinder(item) }
        default: break
        }
    }

    public func handleIncomingURLScheme(_ url: URL) {
        guard url.scheme?.lowercased() == "linkharbor" else { return }
        let comps = URLComponents(url: url, resolvingAgainstBaseURL: false)
        let target = comps?.queryItems?.first(where: { $0.name == "url" })?.value?
            .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !target.isEmpty else { return }
        NSApp.activate(ignoringOtherApps: true)
        if url.host?.lowercased() == "download" {
            quickDirectDownload(url: target)
        } else {
            openScanner(with: target)
        }
    }

    // MARK: - Actions

    public func openScanner(with url: String = "") {
        scannerInitialURL = url.trimmingCharacters(in: .whitespacesAndNewlines)
        showScannerSheet = true
    }

    public func scanPage(url: String, options: ScanOptions) async throws -> ScanResult {
        guard let bridge else { throw RustEngineError.engineClosed }
        return try await Task.detached(priority: .userInitiated) {
            try bridge.scanPage(url: url, options: options)
        }.value
    }

    public func probeLinks(urls: [String]) async throws -> [ProbeInfo] {
        guard let bridge else { throw RustEngineError.engineClosed }
        return try await Task.detached(priority: .userInitiated) {
            try bridge.probeLinks(urls: urls)
        }.value
    }

    public func enqueueLinks(
        _ links: [ScannedLink],
        sourcePage: String?,
        destinationDir: String? = nil,
        startPaused: Bool = false,
        autoCategorize: Bool? = nil,
        passwordHints: [String] = [],
        cookies: String? = nil,
        referer: String? = nil
    ) async throws {
        guard let bridge else { throw RustEngineError.engineClosed }
        let inputs = links.map {
            EnqueueItemInput(
                url: $0.url,
                filename: $0.filename,
                source_page: sourcePage,
                category: $0.category,
                expected_size: $0.size_bytes,
                content_type: $0.content_type,
                password_hints: passwordHints,
                cookies: cookies,
                referer: referer ?? sourcePage
            )
        }
        let req = EnqueueRequest(
            items: inputs,
            destination_dir: destinationDir ?? bookmarkManager.folderURL.path,
            start_paused: startPaused,
            auto_categorize: autoCategorize
        )
        let added = try await Task.detached(priority: .userInitiated) {
            try bridge.enqueue(req)
        }.value
        if let first = added.first {
            selectedDownloadID = first.id
        }
        refreshSnapshotNow()
    }

    public func quickDirectDownload(url: String, cookies: String? = nil, referer: String? = nil) {
        let trimmed = url.trimmingCharacters(in: .whitespacesAndNewlines)
        guard RustBridge.isHTTPURL(trimmed) else { return }
        let link = ScannedLink(
            url: trimmed,
            filename: URL(string: trimmed)?.lastPathComponent.nilIfEmpty ?? "download",
            extensionName: nil,
            category: .other,
            link_text: nil,
            source_kind: "direct",
            size_bytes: nil,
            content_type: nil,
            accepts_ranges: nil,
            is_duplicate: false,
            is_asset_like: false,
            from_target_section: false
        )
        Task {
            do {
                try await enqueueLinks([link], sourcePage: referer, cookies: cookies, referer: referer)
                clipboardWatcher.dismiss()
                showToast(strings.addedToQueue)
            } catch {
                errorAlertMessage = error.localizedDescription
            }
        }
    }

    public func refreshExpiredLink(id: String, newURL: String, cookies: String? = nil) {
        guard let bridge else { return }
        Task.detached(priority: .userInitiated) {
            do {
                _ = try bridge.refreshDownloadURL(id: id, newURL: newURL, cookies: cookies)
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    self.refreshSnapshotNow()
                    self.showToast(self.strings.refreshLink)
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.errorAlertMessage = error.localizedDescription
                }
            }
        }
    }

    public func previewWithQuickLook(_ item: DownloadItem) {
        QuickLookHelper.shared.preview(url: URL(fileURLWithPath: item.save_path))
    }

    public func pause(id: String) {
        runBridgeAction { try $0.pause(id: id) }
    }

    public func resume(id: String) {
        runBridgeAction { try $0.resume(id: id) }
    }

    public func retry(id: String) {
        runBridgeAction { try $0.retry(id: id) }
    }

    public func remove(id: String, deleteFile: Bool) {
        if selectedDownloadID == id { selectedDownloadID = nil }
        runBridgeAction { try $0.remove(id: id, deleteFile: deleteFile) }
    }

    public func pauseAll() {
        runBridgeAction { try $0.pauseAll() }
    }

    public func resumeAll() {
        runBridgeAction { try $0.resumeAll() }
    }

    public func clearCompleted() {
        runBridgeAction { try $0.clearCompleted() }
    }

    public func verifySHA256(id: String) {
        guard let bridge else { return }
        Task.detached(priority: .userInitiated) {
            do {
                _ = try bridge.verifySHA256(id: id)
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    self.refreshSnapshotNow()
                    self.showToast(self.strings.shaVerifiedToast)
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.errorAlertMessage = error.localizedDescription
                }
            }
        }
    }

    public func extractArchive(id: String, destinationDir: String? = nil, password: String? = nil) {
        guard let bridge else { return }
        extractingIDs.insert(id)
        let req = ExtractRequest(
            id: id,
            destination_dir: destinationDir,
            password: password,
            delete_after: nil
        )
        Task.detached(priority: .userInitiated) {
            do {
                let res = try bridge.extractArchive(req)
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    self.extractingIDs.remove(id)
                    self.extractResults[id] = res
                    self.refreshSnapshotNow()
                    if res.success {
                        self.showToast(self.strings.extractedSuccessToast(res.files_count, res.used_password))
                    } else if res.needs_password {
                        self.selectedDownloadID = id
                        self.showInspector = true
                    } else if let msg = res.message {
                        self.errorAlertMessage = msg
                    }
                }
            } catch {
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    self.extractingIDs.remove(id)
                    self.errorAlertMessage = error.localizedDescription
                }
            }
        }
    }

    public func openPathInFinder(_ path: String) {
        let url = URL(fileURLWithPath: path)
        NSWorkspace.shared.open(url)
    }

    public func pickFolder() -> URL? {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false
        panel.directoryURL = bookmarkManager.folderURL
        return panel.runModal() == .OK ? panel.url : nil
    }

    public func updateConfig(_ mutate: (inout EngineConfig) -> Void) {
        var next = snapshot.config
        mutate(&next)
        // Enforce tier caps cleanly
        next.max_concurrent_downloads = min(next.max_concurrent_downloads, storeManager.maxAllowedConcurrent)
        next.segments_per_download = min(next.segments_per_download, storeManager.maxAllowedSegments)
        if !storeManager.isPro {
            next.speed_limit_bps = 0
        }
        guard let bridge else { return }
        Task.detached(priority: .userInitiated) {
            do {
                let updated = try bridge.updateConfig(next)
                await MainActor.run { [weak self] in
                    self?.refreshSnapshotNow()
                    _ = updated
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.errorAlertMessage = error.localizedDescription
                }
            }
        }
    }

    public func chooseDefaultFolder() {
        if let url = bookmarkManager.chooseFolder() {
            updateConfig { $0.default_download_dir = url.path }
        }
    }

    public func exportHistory(format: String) {
        guard storeManager.isPro else {
            showPaywallSheet = true
            return
        }
        guard let bridge else { return }
        Task.detached(priority: .userInitiated) {
            do {
                let text = try bridge.exportHistory(format: format)
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    let panel = NSSavePanel()
                    panel.nameFieldStringValue = "linkharbor-history.\(format)"
                    if panel.runModal() == .OK, let dest = panel.url {
                        do {
                            try text.write(to: dest, atomically: true, encoding: .utf8)
                            self.showToast(self.strings.historyExportedToast)
                        } catch {
                            self.errorAlertMessage = error.localizedDescription
                        }
                    }
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.errorAlertMessage = error.localizedDescription
                }
            }
        }
    }

    public func revealInFinder(_ item: DownloadItem) {
        let url = URL(fileURLWithPath: item.save_path)
        if FileManager.default.fileExists(atPath: url.path) {
            NSWorkspace.shared.activateFileViewerSelecting([url])
        } else {
            NSWorkspace.shared.open(url.deletingLastPathComponent())
        }
    }

    public func openFile(_ item: DownloadItem) {
        let url = URL(fileURLWithPath: item.save_path)
        if FileManager.default.fileExists(atPath: url.path) {
            NSWorkspace.shared.open(url)
        }
    }

    public func copyToClipboard(_ text: String, feedback: String? = nil) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        if let feedback { showToast(feedback) }
    }

    public func showToast(_ msg: String) {
        toastMessage = msg
        Task {
            try? await Task.sleep(nanoseconds: 2_600_000_000)
            if toastMessage == msg {
                toastMessage = nil
            }
        }
    }

    public func categoryCount(_ cat: FileCategory) -> Int {
        snapshot.items.filter { $0.category == cat }.count
    }

    public func fetchHfModel(repo: String, mirror: String?, token: String?) async throws -> HfModelInfo {
        guard let bridge else { throw RustEngineError.engineClosed }
        return try await Task.detached(priority: .userInitiated) {
            try bridge.listHfModelFiles(repo: repo, mirror: mirror, token: token)
        }.value
    }

    public func enqueueHfFiles(_ files: [HfModelFile], repoID: String, token: String?) {
        var headers: [String: String]? = nil
        if let tok = token?.trimmingCharacters(in: .whitespacesAndNewlines), !tok.isEmpty {
            headers = ["Authorization": "Bearer \(tok)"]
        }
        let inputs = files.map { f in
            EnqueueItemInput(
                url: f.download_url,
                filename: f.filename,
                source_page: "https://huggingface.co/\(repoID)",
                category: .code,
                expected_size: f.size_bytes > 0 ? f.size_bytes : nil,
                content_type: nil,
                password_hints: [],
                cookies: nil,
                referer: nil,
                custom_headers: headers,
                expected_sha256: f.sha256,
                source_label: "AI"
            )
        }
        let dest = bookmarkManager.folderURL.path
        runBridgeAction { bridge in
            try bridge.enqueue(EnqueueRequest(
                items: inputs,
                destination_dir: dest,
                start_paused: false,
                auto_categorize: false
            ))
        }
        showToast("Queued \(files.count) model file(s)")
    }

    public func enqueueTorrent(source: String) {
        let dest = bookmarkManager.folderURL.path
        runBridgeAction { bridge in
            try bridge.enqueueTorrent(source: source, destinationDir: dest)
        }
        showToast("Torrent queued")
    }

    public func enqueueMedia(url: String, title: String?, formatID: String?, audioOnly: Bool) {
        let dest = bookmarkManager.folderURL.path
        runBridgeAction { bridge in
            try bridge.enqueueMedia(url: url, title: title, formatID: formatID, audioOnly: audioOnly, destinationDir: dest)
        }
        showToast("Media download queued")
    }

    private func runBridgeAction(_ action: @escaping @Sendable (RustBridge) throws -> Any) {
        guard let bridge else { return }
        Task.detached(priority: .userInitiated) {
            do {
                _ = try action(bridge)
                await MainActor.run { [weak self] in
                    self?.refreshSnapshotNow()
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.errorAlertMessage = error.localizedDescription
                }
            }
        }
    }
}

private extension String {
    var nilIfEmpty: String? {
        let trimmed = trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }
}
