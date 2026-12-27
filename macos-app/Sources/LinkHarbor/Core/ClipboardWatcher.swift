import AppKit
import Foundation

/// Respectful, non-intrusive clipboard monitor that suggests newly copied HTTP(S) URLs.
@MainActor
public final class ClipboardWatcher: ObservableObject {
    @Published public var suggestedURL: String?
    private var timer: Timer?
    private var lastChangeCount: Int
    private var lastSuggested: String?
    public var isEnabled: Bool = true

    public init() {
        self.lastChangeCount = NSPasteboard.general.changeCount
    }

    public func start() {
        stop()
        timer = Timer.scheduledTimer(withTimeInterval: 1.5, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.checkPasteboard()
            }
        }
    }

    public func stop() {
        timer?.invalidate()
        timer = nil
    }

    public func dismiss() {
        suggestedURL = nil
    }

    private func checkPasteboard() {
        guard isEnabled else { return }
        let pb = NSPasteboard.general
        guard pb.changeCount != lastChangeCount else { return }
        lastChangeCount = pb.changeCount

        guard let raw = pb.string(forType: .string)?.trimmingCharacters(in: .whitespacesAndNewlines),
              raw.count <= 2048,
              raw != lastSuggested,
              RustBridge.isHTTPURL(raw)
        else {
            return
        }
        lastSuggested = raw
        suggestedURL = raw
    }
}
