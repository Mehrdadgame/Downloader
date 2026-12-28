import AppKit
import SwiftUI

public struct MenuBarView: View {
    @ObservedObject var state: AppState
    @Environment(\.openWindow) private var openWindow
    @State private var quickLink: String = ""

    private var s: L10n { state.strings }

    public var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                HStack(spacing: 6) {
                    Image(systemName: "arrow.down.circle.fill")
                        .foregroundStyle(state.accentTheme.primaryColor)
                    Text(s.appName)
                        .font(.headline)
                }
                Spacer()
                Text(ByteFormat.speed(state.snapshot.global_speed_bps, persianDigits: s.isFA))
                    .font(.caption.monospacedDigit().weight(.semibold))
                    .foregroundStyle(state.snapshot.global_speed_bps > 1 ? state.accentTheme.primaryColor : .secondary)
            }

            HStack(spacing: 6) {
                TextField(s.quickURLPlaceholder, text: $quickLink)
                    .textFieldStyle(.roundedBorder)
                    .environment(\.layoutDirection, .leftToRight)
                    .onSubmit { triggerQuickScan() }
                Button(s.scanButton) { triggerQuickScan() }
                    .buttonStyle(.borderedProminent)
                    .tint(state.accentTheme.primaryColor)
                    .controlSize(.small)
            }

            Divider()

            let actives = state.snapshot.items.filter { $0.status.isActive || $0.status == .queued }.prefix(4)
            if actives.isEmpty {
                Text(s.noActiveDownloads)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .padding(.vertical, 6)
            } else {
                ForEach(Array(actives)) { item in
                    VStack(alignment: .leading, spacing: 3) {
                        HStack {
                            Text(item.filename)
                                .font(.caption.weight(.medium))
                                .lineLimit(1)
                                .truncationMode(.middle)
                            Spacer()
                            Text("\(Int((item.progressFraction * 100).rounded()))%")
                                .font(.caption2.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                        ProgressView(value: item.progressFraction)
                            .tint(state.accentTheme.primaryColor)
                    }
                }
            }

            Divider()

            HStack(spacing: 8) {
                Button(s.pauseAll) { state.pauseAll() }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .disabled(state.snapshot.active_count == 0 && state.snapshot.queued_count == 0)

                Button(s.resumeAll) { state.resumeAll() }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .disabled(state.snapshot.paused_count == 0)

                Spacer()

                Button(s.openWindow) {
                    NSApp.activate(ignoringOtherApps: true)
                    openWindow(id: "main")
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }

            HStack {
                Button(s.quit) {
                    state.shutdown()
                    NSApp.terminate(nil)
                }
                .buttonStyle(.plain)
                .font(.caption2)
                .foregroundStyle(.secondary)
                Spacer()
            }
        }
        .padding(14)
        .frame(width: 310)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
    }

    private func triggerQuickScan() {
        let trimmed = quickLink.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        quickLink = ""
        NSApp.activate(ignoringOtherApps: true)
        openWindow(id: "main")
        state.openScanner(with: trimmed)
    }
}
