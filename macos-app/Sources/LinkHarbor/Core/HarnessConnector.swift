import AppKit
import Darwin
import Foundation

public enum AIHarnessKind: String, CaseIterable, Identifiable, Sendable {
    case antigravity
    case claudeDesktop
    case claudeCode
    case cursor
    case codex

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .antigravity: return "Antigravity"
        case .claudeDesktop: return "Claude Desktop"
        case .claudeCode: return "Claude Code"
        case .cursor: return "Cursor"
        case .codex: return "Codex CLI"
        }
    }

    public var iconName: String {
        switch self {
        case .antigravity: return "sparkles"
        case .claudeDesktop: return "bubble.left.and.text.bubble.right.fill"
        case .claudeCode: return "terminal.fill"
        case .cursor: return "cursorarrow.rays"
        case .codex: return "chevron.left.forwardslash.chevron.right"
        }
    }

    public var isTOML: Bool { self == .codex }

    /// Real user home directory even when running inside macOS App Sandbox container.
    public static var realHomeDirectory: URL {
        if let pw = getpwuid(getuid()), let dir = pw.pointee.pw_dir {
            return URL(fileURLWithPath: String(cString: dir), isDirectory: true)
        }
        return FileManager.default.homeDirectoryForCurrentUser
    }

    public var configFileURL: URL {
        let h = Self.realHomeDirectory
        switch self {
        case .antigravity: return h.appendingPathComponent(".gemini/config/mcp_config.json")
        case .claudeDesktop: return h.appendingPathComponent("Library/Application Support/Claude/claude_desktop_config.json")
        case .claudeCode: return h.appendingPathComponent(".claude.json")
        case .cursor: return h.appendingPathComponent(".cursor/mcp.json")
        case .codex: return h.appendingPathComponent(".codex/config.toml")
        }
    }

    public var shortDisplayPath: String {
        let h = Self.realHomeDirectory.path
        let p = configFileURL.path
        return p.hasPrefix(h) ? "~" + p.dropFirst(h.count) : p
    }

    public var appOrBinaryPresent: Bool {
        let fm = FileManager.default
        switch self {
        case .antigravity:
            return fm.fileExists(atPath: "/Applications/Antigravity.app")
                || fm.fileExists(atPath: Self.realHomeDirectory.appendingPathComponent(".gemini/config").path)
        case .claudeDesktop:
            return fm.fileExists(atPath: "/Applications/Claude.app")
                || fm.fileExists(atPath: configFileURL.deletingLastPathComponent().path)
        case .claudeCode:
            return fm.fileExists(atPath: "/opt/homebrew/bin/claude")
                || fm.fileExists(atPath: "/usr/local/bin/claude")
                || fm.fileExists(atPath: configFileURL.path)
        case .cursor:
            return fm.fileExists(atPath: "/Applications/Cursor.app")
                || fm.fileExists(atPath: configFileURL.deletingLastPathComponent().path)
        case .codex:
            return fm.fileExists(atPath: "/opt/homebrew/bin/codex")
                || fm.fileExists(atPath: "/usr/local/bin/codex")
                || fm.fileExists(atPath: configFileURL.deletingLastPathComponent().path)
        }
    }
}

public enum HarnessConnectOutcome: Sendable {
    case connected(String)
    case canceled
    case failed(String)
}

@MainActor
public final class HarnessConnector: ObservableObject {
    @Published public var connected: Set<AIHarnessKind> = []
    @Published public var statusMessage: String?

    public var mcpBinaryPath: String {
        let bundled = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/linkharbor-mcp").path
        if FileManager.default.fileExists(atPath: bundled) {
            return bundled
        }
        return "/Applications/LinkHarbor.app/Contents/Helpers/linkharbor-mcp"
    }

    public init() {
        refreshStatuses()
    }

    public func refreshStatuses() {
        var found: Set<AIHarnessKind> = []
        for kind in AIHarnessKind.allCases {
            // Also track locally remembered connections (since Sandbox may block reading external dotfiles without consent)
            let saved = UserDefaults.standard.bool(forKey: "lh.connected.\(kind.rawValue)")
            if saved || Self.fileContainsLinkHarbor(kind) {
                found.insert(kind)
            }
        }
        connected = found
    }

    private static func fileContainsLinkHarbor(_ kind: AIHarnessKind) -> Bool {
        guard let text = try? String(contentsOf: kind.configFileURL, encoding: .utf8) else {
            return false
        }
        return text.contains("linkharbor")
    }

    public func connect(_ kind: AIHarnessKind) -> HarnessConnectOutcome {
        let targetFile = kind.configFileURL
        let bin = mcpBinaryPath

        // 1. Try direct write (succeeds if user previously granted folder access or running unsandboxed)
        if let outcome = tryWriteConfig(kind: kind, fileURL: targetFile, bin: bin, connect: true) {
            return outcome
        }

        // 2. Inside App Sandbox: prompt a single native macOS consent picker already pointed at the config folder!
        guard let grantedDir = promptFolderAccess(for: kind, connect: true) else {
            return .canceled
        }
        let accessing = grantedDir.startAccessingSecurityScopedResource()
        defer { if accessing { grantedDir.stopAccessingSecurityScopedResource() } }

        // Compute exact target file inside the granted directory (either exact file or relative inside parent)
        let writeURL: URL
        if grantedDir.lastPathComponent == targetFile.lastPathComponent {
            writeURL = grantedDir
        } else {
            writeURL = targetFile
        }
        return tryWriteConfig(kind: kind, fileURL: writeURL, bin: bin, connect: true)
            ?? .failed("Could not write to \(writeURL.path). Please select the folder containing \(targetFile.lastPathComponent).")
    }

    public func disconnect(_ kind: AIHarnessKind) -> HarnessConnectOutcome {
        let targetFile = kind.configFileURL
        if let outcome = tryWriteConfig(kind: kind, fileURL: targetFile, bin: mcpBinaryPath, connect: false) {
            return outcome
        }
        guard let grantedDir = promptFolderAccess(for: kind, connect: false) else {
            return .canceled
        }
        let accessing = grantedDir.startAccessingSecurityScopedResource()
        defer { if accessing { grantedDir.stopAccessingSecurityScopedResource() } }
        let writeURL = grantedDir.lastPathComponent == targetFile.lastPathComponent ? grantedDir : targetFile
        return tryWriteConfig(kind: kind, fileURL: writeURL, bin: mcpBinaryPath, connect: false)
            ?? .failed("Could not update \(writeURL.path).")
    }

    private func promptFolderAccess(for kind: AIHarnessKind, connect: Bool) -> URL? {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = true
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = true
        panel.showsHiddenFiles = true
        panel.prompt = connect ? "Grant & Connect" : "Grant & Disconnect"
        let actionWord = connect ? "update" : "remove LinkHarbor from"
        let parent = kind.configFileURL.deletingLastPathComponent()
        let hint: String
        if FileManager.default.fileExists(atPath: parent.path) {
            panel.directoryURL = parent
            hint = "Click '\(panel.prompt ?? "Open")' to allow this folder."
        } else {
            panel.directoryURL = AIHarnessKind.realHomeDirectory
            hint = "Select your Home folder so LinkHarbor can create \(kind.shortDisplayPath)."
        }
        panel.message = "Allow LinkHarbor to safely \(actionWord) \(kind.displayName)'s MCP config (\(kind.shortDisplayPath)). A .bak backup is created automatically. \(hint)"
        return panel.runModal() == .OK ? panel.url : nil
    }

    private func tryWriteConfig(kind: AIHarnessKind, fileURL: URL, bin: String, connect: Bool) -> HarnessConnectOutcome? {
        let fm = FileManager.default
        let dir = fileURL.deletingLastPathComponent()
        do {
            try fm.createDirectory(at: dir, withIntermediateDirectories: true)
            let existing: String
            if fm.fileExists(atPath: fileURL.path) {
                existing = try String(contentsOf: fileURL, encoding: .utf8)
                let backup = fileURL.appendingPathExtension("bak")
                // Best-effort backup (fails silently only when user granted the single file instead of its folder)
                try? existing.write(to: backup, atomically: true, encoding: .utf8)
            } else {
                existing = ""
            }
            let updated: String
            if kind.isTOML {
                updated = Self.mergeTOML(existing: existing, bin: bin, add: connect)
            } else {
                updated = try Self.mergeJSON(existing: existing, bin: bin, add: connect)
            }
            try updated.write(to: fileURL, atomically: true, encoding: .utf8)
            UserDefaults.standard.set(connect, forKey: "lh.connected.\(kind.rawValue)")
            if connect { connected.insert(kind) }
            else { connected.remove(kind) }
            return .connected(fileURL.path)
        } catch let err as NSError {
            if err.domain == NSCocoaErrorDomain && (err.code == NSFileWriteNoPermissionError || err.code == NSFileReadNoPermissionError) {
                return nil
            }
            if err.domain == NSPOSIXErrorDomain && (err.code == Int(EPERM) || err.code == Int(EACCES)) {
                return nil
            }
            return .failed(err.localizedDescription)
        }
    }

    /// Non-destructive JSON merge preserving all existing `mcpServers` entries.
    public static func mergeJSON(existing: String, bin: String, add: Bool) throws -> String {
        let trimmed = existing.trimmingCharacters(in: .whitespacesAndNewlines)
        var root: [String: Any] = [:]
        if !trimmed.isEmpty, let data = trimmed.data(using: .utf8) {
            if let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any] {
                root = obj
            } else {
                throw NSError(domain: "LinkHarbor", code: 1, userInfo: [NSLocalizedDescriptionKey: "Existing JSON file is not an object."])
            }
        }
        var servers = (root["mcpServers"] as? [String: Any]) ?? [:]
        if add {
            servers["linkharbor"] = [
                "command": bin,
                "args": [] as [String]
            ]
        } else {
            servers.removeValue(forKey: "linkharbor")
        }
        root["mcpServers"] = servers
        let outData = try JSONSerialization.data(withJSONObject: root, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
        return (String(data: outData, encoding: .utf8) ?? "{}") + "\n"
    }

    /// Non-destructive TOML merge for Codex CLI (`[mcp_servers.linkharbor]`).
    public static func mergeTOML(existing: String, bin: String, add: Bool) -> String {
        // Strip any previous [mcp_servers.linkharbor] section cleanly
        var kept: [String] = []
        var skipping = false
        for line in existing.components(separatedBy: .newlines) {
            let t = line.trimmingCharacters(in: .whitespaces)
            if t == "[mcp_servers.linkharbor]" {
                skipping = true
                continue
            }
            if skipping && t.hasPrefix("[") && t.hasSuffix("]") {
                skipping = false
            }
            if !skipping {
                kept.append(line)
            }
        }
        while let last = kept.last, last.trimmingCharacters(in: .whitespaces).isEmpty {
            kept.removeLast()
        }
        if add {
            if !kept.isEmpty { kept.append("") }
            kept.append("[mcp_servers.linkharbor]")
            kept.append("command = \"\(bin.replacingOccurrences(of: "\"", with: "\\\""))\"")
            kept.append("args = []")
        }
        return kept.isEmpty ? "" : kept.joined(separator: "\n") + "\n"
    }
}
