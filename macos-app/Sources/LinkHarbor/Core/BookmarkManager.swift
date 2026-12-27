import AppKit
import Foundation

/// Persists user-selected download folder using Security-Scoped Bookmarks (required for Mac App Store Sandbox).
@MainActor
public final class BookmarkManager: ObservableObject {
    private static let bookmarkKey = "com.linkharbor.downloadFolderBookmark"
    @Published public private(set) var folderURL: URL
    private nonisolated(unsafe) var accessingURL: URL?

    public init() {
        if let restored = Self.restoreBookmark() {
            let started = restored.startAccessingSecurityScopedResource()
            self.folderURL = restored
            if started {
                self.accessingURL = restored
            }
        } else {
            let fallback = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first?
                .appendingPathComponent("LinkHarbor", isDirectory: true)
                ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Downloads/LinkHarbor", isDirectory: true)
            try? FileManager.default.createDirectory(at: fallback, withIntermediateDirectories: true)
            self.folderURL = fallback
        }
    }

    deinit {
        accessingURL?.stopAccessingSecurityScopedResource()
    }

    public func chooseFolder() -> URL? {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.allowsMultipleSelection = false
        panel.directoryURL = folderURL

        guard panel.runModal() == .OK, let selected = panel.url else {
            return nil
        }

        accessingURL?.stopAccessingSecurityScopedResource()
        if selected.startAccessingSecurityScopedResource() {
            accessingURL = selected
        }
        folderURL = selected

        if let data = try? selected.bookmarkData(
            options: [.withSecurityScope],
            includingResourceValuesForKeys: nil,
            relativeTo: nil
        ) {
            UserDefaults.standard.set(data, forKey: Self.bookmarkKey)
        }
        return selected
    }

    private static func restoreBookmark() -> URL? {
        guard let data = UserDefaults.standard.data(forKey: bookmarkKey) else { return nil }
        var isStale = false
        guard let url = try? URL(
            resolvingBookmarkData: data,
            options: [.withSecurityScope],
            relativeTo: nil,
            bookmarkDataIsStale: &isStale
        ) else {
            return nil
        }
        if isStale, let fresh = try? url.bookmarkData(
            options: [.withSecurityScope],
            includingResourceValuesForKeys: nil,
            relativeTo: nil
        ) {
            UserDefaults.standard.set(fresh, forKey: bookmarkKey)
        }
        return url
    }
}
