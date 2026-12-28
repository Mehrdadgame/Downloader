import Foundation

public struct UpdateInfo: Identifiable, Sendable {
    public let id: String
    public let version: String
    public let htmlURL: String
    public let notes: String
}

/// Checks GitHub Releases API for newer versions without telemetry or background daemons.
@MainActor
public final class UpdateChecker: ObservableObject {
    public static let currentVersion = "1.2.2"
    private static let latestEndpoint = URL(string: "https://api.github.com/repos/Mehrdadgame/Downloader/releases/latest")!

    @Published public var availableUpdate: UpdateInfo?
    @Published public var isChecking: Bool = false
    @Published public var statusNote: String?

    private struct GitHubRelease: Decodable {
        let tag_name: String
        let html_url: String
        let body: String?
    }

    public func check(silent: Bool = false) async {
        isChecking = true
        if !silent { statusNote = nil }
        defer { isChecking = false }

        var req = URLRequest(url: Self.latestEndpoint)
        req.timeoutInterval = 10
        req.setValue("LinkHarbor/\(Self.currentVersion)", forHTTPHeaderField: "User-Agent")

        do {
            let (data, resp) = try await URLSession.shared.data(for: req)
            guard let http = resp as? HTTPURLResponse, http.statusCode == 200 else {
                if !silent { statusNote = "Could not check GitHub Releases." }
                return
            }
            let rel = try JSONDecoder().decode(GitHubRelease.self, from: data)
            let remote = rel.tag_name.trimmingCharacters(in: CharacterSet(charactersIn: "vV "))
            if Self.isNewer(remote: remote, current: Self.currentVersion) {
                availableUpdate = UpdateInfo(
                    id: remote,
                    version: remote,
                    htmlURL: rel.html_url,
                    notes: rel.body ?? ""
                )
            } else if !silent {
                availableUpdate = nil
                statusNote = "v\(Self.currentVersion)"
            }
        } catch {
            if !silent { statusNote = error.localizedDescription }
        }
    }

    public func dismiss() {
        availableUpdate = nil
    }

    public static func isNewer(remote: String, current: String) -> Bool {
        let r = remote.split(separator: ".").compactMap { Int($0) }
        let c = current.split(separator: ".").compactMap { Int($0) }
        let count = max(r.count, c.count)
        for i in 0..<count {
            let rv = i < r.count ? r[i] : 0
            let cv = i < c.count ? c[i] : 0
            if rv != cv { return rv > cv }
        }
        return false
    }
}
