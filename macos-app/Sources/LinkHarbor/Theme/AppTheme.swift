import AppKit
import SwiftUI

public enum AppearanceMode: String, CaseIterable, Identifiable, Codable {
    case system
    case light
    case dark

    public var id: String { rawValue }

    public var colorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }

    public func applyToApp() {
        switch self {
        case .system: NSApp?.appearance = nil
        case .light: NSApp?.appearance = NSAppearance(named: .aqua)
        case .dark: NSApp?.appearance = NSAppearance(named: .darkAqua)
        }
    }
}

public enum AccentTheme: String, CaseIterable, Identifiable, Codable {
    case harborBlue
    case persianTeal
    case saffronAmber
    case royalViolet
    case forestEmerald

    public var id: String { rawValue }

    public var primaryColor: Color {
        switch self {
        case .harborBlue: return Color(red: 0.04, green: 0.45, blue: 0.90)
        case .persianTeal: return Color(red: 0.05, green: 0.56, blue: 0.55)
        case .saffronAmber: return Color(red: 0.80, green: 0.46, blue: 0.02)
        case .royalViolet: return Color(red: 0.43, green: 0.29, blue: 0.95)
        case .forestEmerald: return Color(red: 0.09, green: 0.56, blue: 0.28)
        }
    }

    public var secondaryColor: Color {
        switch self {
        case .harborBlue: return Color(red: 0.24, green: 0.67, blue: 0.98)
        case .persianTeal: return Color(red: 0.18, green: 0.80, blue: 0.74)
        case .saffronAmber: return Color(red: 0.96, green: 0.68, blue: 0.12)
        case .royalViolet: return Color(red: 0.66, green: 0.50, blue: 0.98)
        case .forestEmerald: return Color(red: 0.24, green: 0.80, blue: 0.48)
        }
    }

    public var gradient: LinearGradient {
        LinearGradient(
            colors: [primaryColor, secondaryColor],
            startPoint: .leading,
            endPoint: .trailing
        )
    }

    public var diagonalGradient: LinearGradient {
        LinearGradient(
            colors: [primaryColor, secondaryColor],
            startPoint: .topLeading,
            endPoint: .bottomTrailing
        )
    }
}

public extension FileCategory {
    var tintColor: Color {
        switch self {
        case .videos: return Color(red: 0.90, green: 0.28, blue: 0.36)
        case .audio: return Color(red: 0.88, green: 0.38, blue: 0.16)
        case .images: return Color(red: 0.14, green: 0.62, blue: 0.82)
        case .documents: return Color(red: 0.18, green: 0.45, blue: 0.88)
        case .archives: return Color(red: 0.62, green: 0.40, blue: 0.12)
        case .software: return Color(red: 0.45, green: 0.30, blue: 0.86)
        case .code: return Color(red: 0.08, green: 0.60, blue: 0.50)
        case .other: return Color.secondary
        }
    }
}

public extension DownloadStatus {
    var badgeColor: Color {
        switch self {
        case .queued: return .secondary
        case .connecting: return .orange
        case .downloading: return .blue
        case .paused: return .yellow
        case .completed: return .green
        case .failed: return .red
        case .canceled: return .gray
        }
    }
}
