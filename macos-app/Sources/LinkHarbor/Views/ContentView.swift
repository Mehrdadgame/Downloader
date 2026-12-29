import AppKit
import SwiftUI
import UniformTypeIdentifiers

public struct ContentView: View {
    @ObservedObject var state: AppState
    @State private var isDropTargeted = false
    @State private var refreshURLInput = ""

    private var s: L10n { state.strings }

    public var body: some View {
        HStack(spacing: 0) {
            SidebarView(state: state)
                .frame(width: 238)
                .background(.ultraThinMaterial)

            Divider()

            VStack(spacing: 0) {
                topBar
                Divider()

                if !state.networkMonitor.isOnline {
                    offlineBanner
                }
                if let update = state.updateChecker.availableUpdate {
                    updateBanner(update)
                }
                if let suggested = state.clipboardWatcher.suggestedURL, state.clipboardMonitorEnabled {
                    clipboardBanner(suggested)
                        .transition(.move(edge: .top).combined(with: .opacity))
                }

                DownloadListView(state: state)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Color(nsColor: .windowBackgroundColor))

            if state.showInspector {
                Divider()
                InspectorView(state: state)
                    .frame(width: 296)
                    .background(.thinMaterial)
            }
        }
        .overlay {
            if isDropTargeted { dropOverlay }
        }
        .overlay(alignment: .bottom) {
            if let toast = state.toastMessage {
                Text(toast)
                    .font(.callout.weight(.medium))
                    .padding(.horizontal, 16)
                    .padding(.vertical, 9)
                    .background(.ultraThinMaterial, in: Capsule())
                    .overlay(Capsule().strokeBorder(Color.primary.opacity(0.1), lineWidth: 0.75))
                    .shadow(color: .black.opacity(0.15), radius: 12, y: 4)
                    .padding(.bottom, 18)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .animation(.spring(duration: 0.28), value: state.clipboardWatcher.suggestedURL)
        .animation(.spring(duration: 0.25), value: state.toastMessage)
        .onDrop(of: [.url, .plainText], isTargeted: $isDropTargeted, perform: handleDrop)
        .sheet(isPresented: $state.showScannerSheet) {
            ScanSheetView(state: state, initialURL: state.scannerInitialURL)
        }
        .sheet(isPresented: $state.showPaywallSheet) {
            PaywallView(state: state)
        }
        .sheet(isPresented: $state.showAIOnboardingSheet) {
            AIOnboardingView(state: state)
        }
        .sheet(isPresented: $state.showToolsSheet) {
            SmartToolsView(state: state)
        }
        .sheet(item: $state.refreshLinkTarget) { target in
            refreshLinkSheet(target)
        }
        .alert(s.errorLabel, isPresented: Binding(
            get: { state.errorAlertMessage != nil },
            set: { if !$0 { state.errorAlertMessage = nil } }
        )) {
            Button(s.ok, role: .cancel) { state.errorAlertMessage = nil }
        } message: {
            Text(state.errorAlertMessage ?? "")
        }
        .tint(state.accentTheme.primaryColor)
        .preferredColorScheme(state.appearanceMode.colorScheme)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
        .frame(minWidth: 1020, minHeight: 640)
    }

    private var topBar: some View {
        HStack(spacing: 10) {
            Text(navigationTitle)
                .font(.headline)

            Spacer()

            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                    .font(.caption)
                TextField(s.searchPlaceholder, text: $state.searchText)
                    .textFieldStyle(.plain)
                    .font(.callout)
                    .frame(width: 170)
                if !state.searchText.isEmpty {
                    Button { state.searchText = "" } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 9)
            .padding(.vertical, 5)
            .background(Color.primary.opacity(0.06), in: RoundedRectangle(cornerRadius: 8, style: .continuous))

            Button {
                state.showToolsSheet = true
            } label: {
                Image(systemName: "wand.and.stars")
            }
            .buttonStyle(.bordered)
            .help("Hugging Face, Torrent / Magnet, Video (yt-dlp)")

            Button {
                state.openScanner()
            } label: {
                Label(s.scanPage, systemImage: "plus")
                    .font(.callout.weight(.semibold))
            }
            .buttonStyle(.borderedProminent)
            .tint(state.accentTheme.primaryColor)
            .controlSize(.regular)

            Button { state.resumeAll() } label: { Image(systemName: "play.fill") }
                .buttonStyle(.bordered)
                .help(s.resumeAll)
                .disabled(state.snapshot.paused_count == 0 && state.snapshot.failed_count == 0)

            Button { state.pauseAll() } label: { Image(systemName: "pause.fill") }
                .buttonStyle(.bordered)
                .help(s.pauseAll)
                .disabled(state.snapshot.active_count == 0 && state.snapshot.queued_count == 0)

            Button { state.clearCompleted() } label: { Image(systemName: "trash") }
                .buttonStyle(.bordered)
                .help(s.clearCompleted)
                .disabled(state.snapshot.completed_count == 0)

            Button { state.showInspector.toggle() } label: {
                Image(systemName: "sidebar.right")
            }
            .buttonStyle(.bordered)
            .help(s.inspector)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .background(.bar)
    }

    private var offlineBanner: some View {
        HStack(spacing: 8) {
            Image(systemName: "wifi.slash")
                .foregroundStyle(.orange)
            Text(s.offlineBanner)
                .font(.caption.weight(.medium))
            Spacer()
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 7)
        .background(Color.orange.opacity(0.14))
        .overlay(alignment: .bottom) { Divider() }
    }

    private func updateBanner(_ info: UpdateInfo) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "arrow.down.circle.fill")
                .foregroundStyle(state.accentTheme.primaryColor)
            Text("\(s.updateAvailableTitle): v\(info.version)")
                .font(.caption.weight(.semibold))
            Spacer()
            Button(s.viewRelease) {
                if let u = URL(string: info.htmlURL) {
                    NSWorkspace.shared.open(u)
                }
            }
            .buttonStyle(.borderedProminent)
            .tint(state.accentTheme.primaryColor)
            .controlSize(.small)
            Button { state.updateChecker.dismiss() } label: {
                Image(systemName: "xmark")
                    .font(.caption2.weight(.bold))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 7)
        .background(state.accentTheme.primaryColor.opacity(0.10))
        .overlay(alignment: .bottom) { Divider() }
    }

    private func refreshLinkSheet(_ target: DownloadItem) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(s.refreshLink)
                .font(.headline)
            Text(target.filename)
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
            Text(s.refreshLinkPrompt)
                .font(.caption)
                .foregroundStyle(.secondary)
            TextField(s.quickURLPlaceholder, text: $refreshURLInput)
                .textFieldStyle(.roundedBorder)
                .environment(\.layoutDirection, .leftToRight)
            HStack {
                Spacer()
                Button(s.cancel) {
                    refreshURLInput = ""
                    state.refreshLinkTarget = nil
                }
                .buttonStyle(.bordered)
                Button(s.resume) {
                    let next = refreshURLInput.trimmingCharacters(in: .whitespacesAndNewlines)
                    if !next.isEmpty {
                        state.refreshExpiredLink(id: target.id, newURL: next)
                    }
                    refreshURLInput = ""
                    state.refreshLinkTarget = nil
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .disabled(refreshURLInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(20)
        .frame(width: 460)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
    }

    private var navigationTitle: String {
        switch state.selectedFilter {
        case .all: return s.allDownloads
        case .active: return s.active
        case .queued: return s.queued
        case .paused: return s.paused
        case .completed: return s.completed
        case .failed: return s.failed
        case .category(let cat): return s.categoryName(cat)
        }
    }

    private func clipboardBanner(_ url: String) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "doc.on.clipboard.fill")
                .foregroundStyle(state.accentTheme.primaryColor)
            VStack(alignment: .leading, spacing: 1) {
                Text(s.clipboardDetected)
                    .font(.caption.weight(.semibold))
                Text(url)
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .environment(\.layoutDirection, .leftToRight)
            }
            Spacer()
            Button(s.scanButton) {
                state.openScanner(with: url)
                state.clipboardWatcher.dismiss()
            }
            .buttonStyle(.borderedProminent)
            .tint(state.accentTheme.primaryColor)
            .controlSize(.small)

            Button(s.directDownload) {
                state.quickDirectDownload(url: url)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)

            Button {
                state.clipboardWatcher.dismiss()
            } label: {
                Image(systemName: "xmark")
                    .font(.caption2.weight(.bold))
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 9)
        .background(state.accentTheme.primaryColor.opacity(0.09))
        .overlay(alignment: .bottom) { Divider() }
    }

    private var dropOverlay: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .fill(.ultraThinMaterial)
                .padding(14)
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .strokeBorder(state.accentTheme.primaryColor, style: StrokeStyle(lineWidth: 2.5, dash: [10, 8]))
                .padding(14)
            VStack(spacing: 10) {
                Image(systemName: "arrow.down.circle.fill")
                    .font(.system(size: 46))
                    .foregroundStyle(state.accentTheme.diagonalGradient)
                Text(s.dropToScan)
                    .font(.title3.weight(.semibold))
            }
        }
    }

    private func handleDrop(providers: [NSItemProvider]) -> Bool {
        for provider in providers {
            if provider.canLoadObject(ofClass: URL.self) {
                _ = provider.loadObject(ofClass: URL.self) { url, _ in
                    guard let url else { return }
                    Task { @MainActor in state.openScanner(with: url.absoluteString) }
                }
                return true
            }
            if provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
                provider.loadItem(forTypeIdentifier: UTType.plainText.identifier, options: nil) { data, _ in
                    let text: String?
                    if let s = data as? String { text = s }
                    else if let d = data as? Data { text = String(data: d, encoding: .utf8) }
                    else { text = nil }
                    guard let text else { return }
                    Task { @MainActor in state.openScanner(with: text) }
                }
                return true
            }
        }
        return false
    }
}
