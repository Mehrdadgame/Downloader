import SwiftUI
import UniformTypeIdentifiers

public struct ContentView: View {
    @ObservedObject var state: AppState
    @State private var isDropTargeted = false

    private var s: L10n { state.strings }

    public var body: some View {
        NavigationSplitView {
            SidebarView(state: state)
        } detail: {
            VStack(spacing: 0) {
                if let suggested = state.clipboardWatcher.suggestedURL, state.clipboardMonitorEnabled {
                    clipboardBanner(suggested)
                        .transition(.move(edge: .top).combined(with: .opacity))
                }

                DownloadListView(state: state)
            }
            .navigationTitle(navigationTitle)
            .searchable(text: $state.searchText, placement: .toolbar, prompt: s.searchPlaceholder)
            .toolbar {
                ToolbarItemGroup(placement: .primaryAction) {
                    Button {
                        state.openScanner()
                    } label: {
                        Label(s.scanPage, systemImage: "plus.circle.fill")
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(state.accentTheme.primaryColor)
                    .keyboardShortcut("n", modifiers: .command)

                    Button {
                        state.resumeAll()
                    } label: {
                        Image(systemName: "play.fill")
                    }
                    .help(s.resumeAll)
                    .disabled(state.snapshot.paused_count == 0 && state.snapshot.failed_count == 0)

                    Button {
                        state.pauseAll()
                    } label: {
                        Image(systemName: "pause.fill")
                    }
                    .help(s.pauseAll)
                    .disabled(state.snapshot.active_count == 0 && state.snapshot.queued_count == 0)

                    Button {
                        state.clearCompleted()
                    } label: {
                        Image(systemName: "trash")
                    }
                    .help(s.clearCompleted)
                    .disabled(state.snapshot.completed_count == 0)

                    Button {
                        state.showInspector.toggle()
                    } label: {
                        Image(systemName: "sidebar.right")
                    }
                    .help(s.inspector)
                }
            }
            .inspector(isPresented: $state.showInspector) {
                InspectorView(state: state)
            }
            .overlay {
                if isDropTargeted {
                    dropOverlay
                }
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
        }
        .sheet(isPresented: $state.showScannerSheet) {
            ScanSheetView(state: state, initialURL: state.scannerInitialURL)
        }
        .sheet(isPresented: $state.showPaywallSheet) {
            PaywallView(state: state)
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
        .frame(minWidth: 960, minHeight: 620)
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
                    Task { @MainActor in
                        state.openScanner(with: url.absoluteString)
                    }
                }
                return true
            }
            if provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier) {
                provider.loadItem(forTypeIdentifier: UTType.plainText.identifier, options: nil) { data, _ in
                    let text: String?
                    if let s = data as? String {
                        text = s
                    } else if let d = data as? Data {
                        text = String(data: d, encoding: .utf8)
                    } else {
                        text = nil
                    }
                    guard let text else { return }
                    Task { @MainActor in
                        state.openScanner(with: text)
                    }
                }
                return true
            }
        }
        return false
    }
}
