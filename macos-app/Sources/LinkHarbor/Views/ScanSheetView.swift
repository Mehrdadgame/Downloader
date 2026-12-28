import AppKit
import SwiftUI

enum ScanMode: String, CaseIterable, Identifiable {
    case webpage
    case batch
    case html

    var id: String { rawValue }
}

public struct ScanSheetView: View {
    @ObservedObject var state: AppState
    @Environment(\.dismiss) private var dismiss

    @State private var mode: ScanMode = .webpage
    @State private var urlInput: String
    @State private var rawHTMLInput: String = ""
    @State private var baseURLInput: String = ""

    @State private var isScanning = false
    @State private var isProbing = false
    @State private var isEnqueueing = false
    @State private var scanError: String?
    @State private var pageTitle: String?
    @State private var discoveredLinks: [ScannedLink] = []
    @State private var selectedURLs: Set<String> = []
    @State private var warnings: [String] = []

    // Filters
    @State private var filterText: String = ""
    @State private var useRegex: Bool = false
    @State private var selectedCategory: FileCategory?
    @State private var disabledExtensions: Set<String> = []
    @State private var includeImages: Bool = false
    @State private var includeAssets: Bool = false
    @State private var hideDuplicates: Bool = true
    @State private var requiresBrowser: Bool = false
    @State private var gateReason: String?
    @State private var showBrowserSheet: Bool = false
    @State private var detectedPasswords: [String] = []
    @State private var maxPages: Int = 1
    @State private var isDirectoryIndex: Bool = false
    @State private var pagesScanned: Int = 1
    @State private var gridView: Bool = false
    @State private var renameTemplate: String = ""
    @State private var stripText: String = ""
    @State private var sessionCookies: String?
    @State private var sessionReferer: String?

    // Destination & behavior
    @State private var customFolder: URL?
    @State private var autoCategorize: Bool = true
    @State private var startImmediately: Bool = true

    private var s: L10n { state.strings }

    public init(state: AppState, initialURL: String = "") {
        self.state = state
        _urlInput = State(initialValue: initialURL)
        _autoCategorize = State(initialValue: state.snapshot.config.auto_categorize_folders)
        _startImmediately = State(initialValue: state.snapshot.config.start_immediately)
    }

    private struct FileTypeBucket: Identifiable {
        let key: String
        let label: String
        let count: Int
        let totalBytes: UInt64
        var id: String { key }
    }

    private func extKey(for link: ScannedLink) -> String {
        if let e = link.extensionName?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(), !e.isEmpty {
            return e
        }
        return "other"
    }

    private var discoveredFileTypes: [FileTypeBucket] {
        var counts: [String: (Int, UInt64)] = [:]
        for link in discoveredLinks {
            if hideDuplicates && link.is_duplicate { continue }
            let k = extKey(for: link)
            let prev = counts[k] ?? (0, 0)
            counts[k] = (prev.0 + 1, prev.1 + (link.size_bytes ?? 0))
        }
        return counts
            .map { key, val in
                FileTypeBucket(
                    key: key,
                    label: key == "other" ? s.categoryName(.other) : ".\(key.uppercased())",
                    count: val.0,
                    totalBytes: val.1
                )
            }
            .sorted { a, b in
                if a.count != b.count { return a.count > b.count }
                return a.key < b.key
            }
    }

    private var filteredLinks: [ScannedLink] {
        let q = filterText.trimmingCharacters(in: .whitespacesAndNewlines)
        let compiledRegex: NSRegularExpression? = (useRegex && !q.isEmpty)
            ? try? NSRegularExpression(pattern: q, options: [.caseInsensitive])
            : nil

        return discoveredLinks.filter { link in
            if hideDuplicates && link.is_duplicate { return false }
            if disabledExtensions.contains(extKey(for: link)) { return false }
            if let cat = selectedCategory, link.category != cat { return false }
            if q.isEmpty { return true }
            if useRegex && state.storeManager.isPro {
                guard let regex = compiledRegex else { return false }
                let hay = "\(link.filename) \(link.url) \(link.link_text ?? "")"
                return regex.firstMatch(in: hay, range: NSRange(hay.startIndex..., in: hay)) != nil
            }
            let lower = q.lowercased()
            return link.filename.lowercased().contains(lower)
                || link.url.lowercased().contains(lower)
                || (link.link_text?.lowercased().contains(lower) ?? false)
        }
    }

    private var selectedLinksList: [ScannedLink] {
        discoveredLinks.filter { link in
            selectedURLs.contains(link.url) && !disabledExtensions.contains(extKey(for: link))
        }
    }

    private func toggleFileType(_ key: String) {
        if disabledExtensions.contains(key) {
            disabledExtensions.remove(key)
            // Automatically re-select non-duplicate links of this re-enabled type
            for link in discoveredLinks where extKey(for: link) == key && !link.is_duplicate {
                selectedURLs.insert(link.url)
            }
        } else {
            disabledExtensions.insert(key)
            // Immediately deselect all links of this excluded type so only target files download
            for link in discoveredLinks where extKey(for: link) == key {
                selectedURLs.remove(link.url)
            }
        }
    }

    private var totalSelectedBytes: UInt64 {
        selectedLinksList.reduce(0) { $0 + ($1.size_bytes ?? 0) }
    }

    public var body: some View {
        VStack(spacing: 0) {
            headerBar
            Divider()
            inputSection
            Divider()

            if !discoveredLinks.isEmpty {
                filterBar
                Divider()
                linksList
            } else {
                emptyScanArea
            }

            Divider()
            footerBar
        }
        .frame(minWidth: 780, idealWidth: 860, minHeight: 560, idealHeight: 640)
        .tint(state.accentTheme.primaryColor)
        .preferredColorScheme(state.appearanceMode.colorScheme)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
        .onAppear {
            if !urlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                if urlInput.contains("\n") {
                    mode = .batch
                }
                Task { await runScan() }
            }
        }
        .sheet(isPresented: $showBrowserSheet) {
            InteractiveBrowserView(
                state: state,
                initialURL: urlInput,
                onExtractedHTML: { finalURL, html, cookies in
                    sessionCookies = cookies
                    sessionReferer = finalURL
                    Task { await scanRenderedHTML(finalURL: finalURL, html: html, cookies: cookies) }
                },
                onDirectDownload: { downloadURL, cookies, referer in
                    state.quickDirectDownload(url: downloadURL, cookies: cookies, referer: referer)
                    state.showToast(state.strings.addedToQueue)
                }
            )
        }
    }

    private var headerBar: some View {
        HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 9, style: .continuous)
                    .fill(state.accentTheme.diagonalGradient)
                    .frame(width: 30, height: 30)
                Image(systemName: "sparkle.magnifyingglass")
                    .font(.system(size: 14, weight: .bold))
                    .foregroundStyle(.white)
            }
            VStack(alignment: .leading, spacing: 1) {
                Text(s.scannerTitle)
                    .font(.headline)
                if let title = pageTitle, !title.isEmpty {
                    Text(title)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
            Spacer()
            Picker("", selection: $mode) {
                Text(s.modeWebpage).tag(ScanMode.webpage)
                Text(s.modeBatch).tag(ScanMode.batch)
                Text(s.modeHTML).tag(ScanMode.html)
            }
            .pickerStyle(.segmented)
            .frame(maxWidth: 340)

            Button(s.close) { dismiss() }
                .keyboardShortcut(.escape, modifiers: [])
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 12)
    }

    private var inputSection: some View {
        VStack(alignment: .leading, spacing: 10) {
            if mode == .webpage {
                HStack(spacing: 8) {
                    TextField(s.quickURLPlaceholder, text: $urlInput)
                        .textFieldStyle(.roundedBorder)
                        .environment(\.layoutDirection, .leftToRight)
                        .onSubmit { Task { await runScan() } }

                    Button(s.paste) {
                        if let text = NSPasteboard.general.string(forType: .string) {
                            urlInput = text.trimmingCharacters(in: .whitespacesAndNewlines)
                        }
                    }
                    .buttonStyle(.bordered)

                    Button {
                        Task { await runScan() }
                    } label: {
                        HStack(spacing: 6) {
                            if isScanning {
                                ProgressView().controlSize(.small)
                            }
                            Text(isScanning ? s.scanning : s.scanButton)
                        }
                        .frame(minWidth: 80)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(state.accentTheme.primaryColor)
                    .disabled(isScanning || urlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            } else if mode == .batch {
                VStack(alignment: .leading, spacing: 6) {
                    TextEditor(text: $urlInput)
                        .font(.system(size: 12, design: .monospaced))
                        .frame(height: 82)
                        .environment(\.layoutDirection, .leftToRight)
                        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.14)))
                    HStack {
                        Text(s.batchPlaceholder)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        Spacer()
                        Button(s.scanButton) {
                            Task { await runScan() }
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(state.accentTheme.primaryColor)
                        .disabled(isScanning || urlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            } else {
                VStack(alignment: .leading, spacing: 6) {
                    TextField(s.baseURLOptional, text: $baseURLInput)
                        .textFieldStyle(.roundedBorder)
                        .environment(\.layoutDirection, .leftToRight)
                    TextEditor(text: $rawHTMLInput)
                        .font(.system(size: 11.5, design: .monospaced))
                        .frame(height: 82)
                        .environment(\.layoutDirection, .leftToRight)
                        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(Color.primary.opacity(0.14)))
                    HStack {
                        Text(s.htmlPlaceholder)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        Spacer()
                        Button(s.scanButton) {
                            Task { await runScan() }
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(state.accentTheme.primaryColor)
                        .disabled(isScanning || rawHTMLInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                }
            }

            HStack(spacing: 14) {
                Toggle(s.includeImages, isOn: $includeImages)
                Toggle(s.includeAssets, isOn: $includeAssets)
                Toggle(s.hideDuplicates, isOn: $hideDuplicates)
                if mode == .webpage {
                    Stepper("\(s.pagesLabel): \(maxPages)", value: $maxPages, in: 1...10)
                        .fixedSize()
                }
                Spacer()
                if mode == .webpage && !urlInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Button {
                        showBrowserSheet = true
                    } label: {
                        Label(s.openInBrowser, systemImage: "safari")
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
                if !discoveredLinks.isEmpty {
                    Button {
                        Task { await runProbe() }
                    } label: {
                        HStack(spacing: 5) {
                            if isProbing { ProgressView().controlSize(.small) }
                            Image(systemName: "waveform.path.ecg")
                            Text(isProbing ? s.probing : s.probeSizes)
                        }
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .disabled(isProbing)
                }
            }
            .toggleStyle(.checkbox)
            .font(.caption)

            if isDirectoryIndex || sessionCookies != nil || pagesScanned > 1 {
                HStack(spacing: 8) {
                    if isDirectoryIndex {
                        badge(s.directoryIndexBadge, color: .teal)
                    }
                    if pagesScanned > 1 {
                        badge("\(s.pagesLabel): \(pagesScanned)", color: state.accentTheme.primaryColor)
                    }
                    if let c = sessionCookies, !c.isEmpty {
                        badge(s.browserSessionBadge, color: .green)
                    }
                    Spacer()
                }
            }
            if !detectedPasswords.isEmpty {
                HStack(spacing: 8) {
                    Image(systemName: "key.fill")
                        .font(.caption)
                        .foregroundStyle(state.accentTheme.primaryColor)
                    Text("\(s.detectedPasswordLabel):")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.secondary)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(detectedPasswords, id: \.self) { pw in
                                Button {
                                    state.copyToClipboard(pw, feedback: s.copyURL)
                                } label: {
                                    Text(pw)
                                        .font(.caption2.monospaced().weight(.medium))
                                        .padding(.horizontal, 7)
                                        .padding(.vertical, 2)
                                        .background(state.accentTheme.primaryColor.opacity(0.12), in: Capsule())
                                        .foregroundStyle(state.accentTheme.primaryColor)
                                }
                                .buttonStyle(.plain)
                                .environment(\.layoutDirection, .leftToRight)
                            }
                        }
                    }
                    Spacer()
                }
            }
            if requiresBrowser {
                HStack(alignment: .top, spacing: 10) {
                    Image(systemName: "safari.fill")
                        .font(.title3)
                        .foregroundStyle(.orange)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(s.browserDetectedTitle)
                            .font(.callout.weight(.semibold))
                        Text(s.browserDetectedBody)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    Button {
                        showBrowserSheet = true
                    } label: {
                        Label(s.openInBrowser, systemImage: "arrow.up.forward.app")
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(.orange)
                    .controlSize(.small)
                }
                .padding(11)
                .background(Color.orange.opacity(0.11), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(Color.orange.opacity(0.35), lineWidth: 0.75))
            }
            if let err = scanError {
                Label(err, systemImage: "exclamationmark.triangle.fill")
                    .font(.caption)
                    .foregroundStyle(.red)
            }
            if !warnings.isEmpty {
                ForEach(warnings, id: \.self) { w in
                    Label(w, systemImage: "info.circle")
                        .font(.caption2)
                        .foregroundStyle(.orange)
                }
            }
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 12)
        .background(Color(nsColor: .controlBackgroundColor).opacity(0.45))
    }

    private var filterBar: some View {
        VStack(spacing: 8) {
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                TextField(s.filterLinksPlaceholder, text: $filterText)
                    .textFieldStyle(.plain)
                Toggle(s.regexFilter, isOn: Binding(
                    get: { useRegex },
                    set: { newVal in
                        if newVal && !state.storeManager.isPro {
                            state.showPaywallSheet = true
                        } else {
                            useRegex = newVal
                        }
                    }
                ))
                .toggleStyle(.button)
                .controlSize(.small)

                Divider().frame(height: 16)

                Button(s.selectAll) {
                    selectedURLs.formUnion(filteredLinks.map(\.url))
                }
                .buttonStyle(.borderless)
                .font(.caption.weight(.medium))

                Button(s.deselectAll) {
                    selectedURLs.subtract(filteredLinks.map(\.url))
                }
                .buttonStyle(.borderless)
                .font(.caption)

                Divider().frame(height: 16)

                Button { gridView.toggle() } label: {
                    Image(systemName: gridView ? "list.bullet" : "square.grid.2x2")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
                .help(gridView ? s.viewList : s.viewGrid)
            }

            HStack(spacing: 8) {
                Text(s.renameTemplateLabel)
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.secondary)
                TextField(s.renameHint, text: $renameTemplate)
                    .textFieldStyle(.roundedBorder)
                    .font(.caption)
                    .frame(maxWidth: 210)
                    .environment(\.layoutDirection, .leftToRight)
                TextField(s.stripTextPlaceholder, text: $stripText)
                    .textFieldStyle(.roundedBorder)
                    .font(.caption)
                    .frame(maxWidth: 160)
                    .environment(\.layoutDirection, .leftToRight)
                Spacer()
            }

            if !discoveredFileTypes.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        Text(s.fileTypesLabel)
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .padding(.trailing, 2)

                        ForEach(discoveredFileTypes) { bucket in
                            let enabled = !disabledExtensions.contains(bucket.key)
                            Button {
                                toggleFileType(bucket.key)
                            } label: {
                                HStack(spacing: 4) {
                                    Image(systemName: enabled ? "checkmark.circle.fill" : "xmark.circle")
                                        .font(.system(size: 10, weight: .bold))
                                    Text(bucket.label)
                                        .strikethrough(!enabled)
                                    Text("(\(bucket.count))")
                                        .font(.system(size: 9.5).monospacedDigit())
                                        .opacity(0.85)
                                    if bucket.totalBytes > 0 {
                                        Text("· \(ByteFormat.bytes(bucket.totalBytes))")
                                            .font(.system(size: 9).monospacedDigit())
                                            .opacity(0.75)
                                    }
                                }
                                .font(.caption2.weight(.semibold))
                                .padding(.horizontal, 9)
                                .padding(.vertical, 4)
                                .background(
                                    enabled ? state.accentTheme.primaryColor.opacity(0.16) : Color.primary.opacity(0.05),
                                    in: Capsule()
                                )
                                .overlay(
                                    Capsule()
                                        .strokeBorder(
                                            enabled ? state.accentTheme.primaryColor.opacity(0.55) : Color.primary.opacity(0.14),
                                            lineWidth: 0.75
                                        )
                                )
                                .foregroundStyle(enabled ? state.accentTheme.primaryColor : .secondary)
                            }
                            .buttonStyle(.plain)
                        }

                        if !disabledExtensions.isEmpty {
                            Button(s.resetTypes) {
                                disabledExtensions.removeAll()
                                selectedURLs.formUnion(discoveredLinks.filter { !$0.is_duplicate }.map(\.url))
                            }
                            .buttonStyle(.borderless)
                            .font(.caption2.weight(.medium))
                            .foregroundStyle(state.accentTheme.primaryColor)
                        }
                    }
                }
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    categoryChip(nil, title: "\(s.allDownloads) (\(discoveredLinks.count))")
                    ForEach(FileCategory.allCases) { cat in
                        let cnt = discoveredLinks.filter { $0.category == cat }.count
                        if cnt > 0 {
                            categoryChip(cat, title: "\(s.categoryName(cat)) (\(cnt))")
                        }
                    }
                }
            }
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 9)
    }

    private func categoryChip(_ cat: FileCategory?, title: String) -> some View {
        let isActive = selectedCategory == cat
        return Button {
            selectedCategory = cat
        } label: {
            Text(title)
                .font(.caption.weight(isActive ? .semibold : .regular))
                .padding(.horizontal, 10)
                .padding(.vertical, 4)
                .background(isActive ? state.accentTheme.primaryColor : Color.primary.opacity(0.07), in: Capsule())
                .foregroundStyle(isActive ? .white : .primary)
        }
        .buttonStyle(.plain)
    }

    private var linksList: some View {
        Group {
            if gridView {
                ScrollView {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 140), spacing: 10)], spacing: 10) {
                        ForEach(filteredLinks) { link in
                            let isSelected = selectedURLs.contains(link.url)
                            VStack(spacing: 6) {
                                ZStack(alignment: .topTrailing) {
                                    if link.category == .images, let u = URL(string: link.url) {
                                        AsyncImage(url: u) { phase in
                                            switch phase {
                                            case .success(let img):
                                                img.resizable().scaledToFill()
                                            default:
                                                Image(systemName: link.category.symbolName)
                                                    .font(.title2)
                                                    .foregroundStyle(link.category.tintColor)
                                            }
                                        }
                                        .frame(height: 86)
                                        .frame(maxWidth: .infinity)
                                        .clipped()
                                        .background(Color.primary.opacity(0.05))
                                        .clipShape(RoundedRectangle(cornerRadius: 8))
                                    } else {
                                        RoundedRectangle(cornerRadius: 8)
                                            .fill(link.category.tintColor.opacity(0.14))
                                            .frame(height: 86)
                                            .overlay(
                                                Image(systemName: link.category.symbolName)
                                                    .font(.title2)
                                                    .foregroundStyle(link.category.tintColor)
                                            )
                                    }
                                    Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                                        .foregroundStyle(isSelected ? state.accentTheme.primaryColor : .secondary)
                                        .padding(6)
                                }
                                Text(link.filename)
                                    .font(.caption2.weight(.medium))
                                    .lineLimit(1)
                                    .truncationMode(.middle)
                            }
                            .padding(6)
                            .background(isSelected ? state.accentTheme.primaryColor.opacity(0.12) : Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 10))
                            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(isSelected ? state.accentTheme.primaryColor.opacity(0.55) : Color.clear, lineWidth: 1))
                            .onTapGesture {
                                if isSelected { selectedURLs.remove(link.url) }
                                else { selectedURLs.insert(link.url) }
                            }
                        }
                    }
                    .padding(14)
                }
            } else {
                List {
                    if filteredLinks.isEmpty {
                        Text(s.noLinksFound)
                            .foregroundStyle(.secondary)
                            .padding(.vertical, 24)
                            .frame(maxWidth: .infinity, alignment: .center)
                    } else {
                        ForEach(filteredLinks) { link in
                            let isSelected = selectedURLs.contains(link.url)
                            HStack(spacing: 10) {
                                Toggle("", isOn: Binding(
                                    get: { isSelected },
                                    set: { checked in
                                        if checked { selectedURLs.insert(link.url) }
                                        else { selectedURLs.remove(link.url) }
                                    }
                                ))
                                .toggleStyle(.checkbox)
                                .labelsHidden()

                                Image(systemName: link.category.symbolName)
                                    .font(.system(size: 14, weight: .semibold))
                                    .foregroundStyle(link.category.tintColor)
                                    .frame(width: 22)

                                VStack(alignment: .leading, spacing: 2) {
                                    HStack(spacing: 6) {
                                        Text(link.filename)
                                            .font(.system(size: 12.5, weight: .medium))
                                            .lineLimit(1)
                                            .truncationMode(.middle)
                                        if link.from_target_section == true {
                                            badge(s.targetSectionBadge, color: state.accentTheme.primaryColor)
                                        }
                                        if link.is_duplicate {
                                            badge(s.duplicateBadge, color: .orange)
                                        }
                                        if link.accepts_ranges == true {
                                            badge("⚡ \(s.resumableBadge)", color: .green)
                                        }
                                    }
                                    HStack(spacing: 8) {
                                        Text(link.url)
                                            .font(.caption2)
                                            .foregroundStyle(.secondary)
                                            .lineLimit(1)
                                            .truncationMode(.middle)
                                            .environment(\.layoutDirection, .leftToRight)
                                    }
                                }

                                Spacer()

                                if let sz = link.size_bytes {
                                    Text(ByteFormat.bytes(sz, persianDigits: s.isFA))
                                        .font(.caption.monospacedDigit().weight(.medium))
                                        .foregroundStyle(.secondary)
                                } else if let ext = link.extensionName {
                                    Text(ext.uppercased())
                                        .font(.system(size: 9.5, weight: .bold))
                                        .foregroundStyle(.secondary)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Color.primary.opacity(0.06), in: RoundedRectangle(cornerRadius: 4))
                                }
                            }
                            .padding(.vertical, 3)
                            .contentShape(Rectangle())
                            .onTapGesture {
                                if isSelected { selectedURLs.remove(link.url) }
                                else { selectedURLs.insert(link.url) }
                            }
                        }
                    }
                }
                .listStyle(.inset(alternatesRowBackgrounds: true))
            }
        }
    }

    private var emptyScanArea: some View {
        VStack(spacing: 12) {
            if isScanning {
                ProgressView()
                    .controlSize(.large)
                Text(s.scanning)
                    .foregroundStyle(.secondary)
            } else {
                Image(systemName: "globe.badge.chevron.backward")
                    .font(.system(size: 40))
                    .foregroundStyle(state.accentTheme.primaryColor.opacity(0.65))
                Text(s.scanHint)
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 460)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(32)
    }

    private var footerBar: some View {
        HStack(spacing: 12) {
            Button {
                if let picked = state.bookmarkManager.chooseFolder() {
                    customFolder = picked
                }
            } label: {
                Label((customFolder ?? state.bookmarkManager.folderURL).lastPathComponent, systemImage: "folder")
                    .lineLimit(1)
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            .help((customFolder ?? state.bookmarkManager.folderURL).path)

            Toggle(s.autoCategorize, isOn: $autoCategorize)
                .toggleStyle(.checkbox)
                .font(.caption)

            Toggle(s.startImmediately, isOn: $startImmediately)
                .toggleStyle(.checkbox)
                .font(.caption)

            Spacer()

            if !discoveredLinks.isEmpty {
                Text(s.selectedSummary(selectedLinksList.count, totalSelectedBytes))
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(.secondary)
            }

            Button {
                Task { await enqueueSelected() }
            } label: {
                HStack(spacing: 6) {
                    if isEnqueueing { ProgressView().controlSize(.small) }
                    Text(s.downloadCount(selectedLinksList.count))
                }
                .padding(.horizontal, 8)
            }
            .buttonStyle(.borderedProminent)
            .tint(state.accentTheme.primaryColor)
            .disabled(selectedLinksList.isEmpty || isEnqueueing)
            .keyboardShortcut(.return, modifiers: .command)
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 12)
    }

    private func badge(_ text: String, color: Color) -> some View {
        Text(text)
            .font(.system(size: 9, weight: .bold))
            .foregroundStyle(color)
            .padding(.horizontal, 5)
            .padding(.vertical, 1.5)
            .background(color.opacity(0.14), in: Capsule())
    }

    private func runScan() async {
        scanError = nil
        warnings = []
        requiresBrowser = false
        gateReason = nil
        isScanning = true
        defer { isScanning = false }

        let targetURL = mode == .html
            ? (baseURLInput.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "https://local.html/" : baseURLInput)
            : urlInput

        let opts = ScanOptions(
            include_page_assets: includeAssets,
            include_images: includeImages,
            deduplicate: true,
            raw_html: mode == .html ? rawHTMLInput : nil,
            max_pages: mode == .webpage ? maxPages : 1,
            cookies: sessionCookies,
            referer: sessionReferer
        )

        do {
            let result = try await state.scanPage(url: targetURL, options: opts)
            pageTitle = result.page_title
            discoveredLinks = result.links
            warnings = result.warnings
            requiresBrowser = result.requires_browser ?? false
            gateReason = result.gate_reason
            detectedPasswords = result.detected_passwords ?? []
            isDirectoryIndex = result.is_directory_index ?? false
            pagesScanned = result.pages_scanned ?? 1
            disabledExtensions.removeAll()
            selectedCategory = nil
            // Pre-select non-duplicate downloadable items automatically!
            selectedURLs = Set(result.links.filter { !$0.is_duplicate }.map(\.url))
        } catch {
            scanError = error.localizedDescription
        }
    }

    private func scanRenderedHTML(finalURL: String, html: String, cookies: String?) async {
        scanError = nil
        warnings = []
        requiresBrowser = false
        gateReason = nil
        isScanning = true
        defer { isScanning = false }

        let opts = ScanOptions(
            include_page_assets: includeAssets,
            include_images: includeImages,
            deduplicate: true,
            raw_html: html,
            cookies: cookies,
            referer: finalURL
        )
        do {
            let result = try await state.scanPage(url: finalURL, options: opts)
            pageTitle = result.page_title
            discoveredLinks = result.links
            warnings = result.warnings
            detectedPasswords = result.detected_passwords ?? []
            isDirectoryIndex = result.is_directory_index ?? false
            pagesScanned = result.pages_scanned ?? 1
            disabledExtensions.removeAll()
            selectedCategory = nil
            // Keep target-section or non-duplicate downloadable files pre-selected
            let sectionMatches = result.links.filter { $0.from_target_section == true && !$0.is_duplicate }
            if !sectionMatches.isEmpty {
                selectedURLs = Set(sectionMatches.map(\.url))
            } else {
                selectedURLs = Set(result.links.filter { !$0.is_duplicate }.map(\.url))
            }
            if result.links.isEmpty {
                requiresBrowser = result.requires_browser ?? false
                gateReason = result.gate_reason
            }
        } catch {
            scanError = error.localizedDescription
        }
    }

    private func runProbe() async {
        isProbing = true
        defer { isProbing = false }
        let urls = filteredLinks.prefix(60).map(\.url)
        do {
            let infos = try await state.probeLinks(urls: Array(urls))
            var byURL: [String: ProbeInfo] = [:]
            for info in infos { byURL[info.url] = info }
            for idx in discoveredLinks.indices {
                if let info = byURL[discoveredLinks[idx].url] {
                    discoveredLinks[idx].size_bytes = info.total_bytes
                    discoveredLinks[idx].content_type = info.content_type
                    discoveredLinks[idx].accepts_ranges = info.accepts_ranges
                    if let realName = info.filename, !realName.isEmpty {
                        discoveredLinks[idx].filename = realName
                    }
                }
            }
        } catch {
            scanError = error.localizedDescription
        }
    }

    private func applyRenameTemplate(_ link: ScannedLink, index: Int) -> ScannedLink {
        var copy = link
        let strip = stripText.trimmingCharacters(in: .whitespacesAndNewlines)
        var baseName = copy.filename
        if !strip.isEmpty {
            baseName = baseName.replacingOccurrences(of: strip, with: "")
        }
        let tpl = renameTemplate.trimmingCharacters(in: .whitespacesAndNewlines)
        if !tpl.isEmpty {
            let ext = (baseName as NSString).pathExtension
            let stem = (baseName as NSString).deletingPathExtension
            let idx2 = String(format: "%02d", index)
            let idx3 = String(format: "%03d", index)
            baseName = tpl
                .replacingOccurrences(of: "{index:03}", with: idx3)
                .replacingOccurrences(of: "{index:02}", with: idx2)
                .replacingOccurrences(of: "{index}", with: "\(index)")
                .replacingOccurrences(of: "{name}", with: stem)
                .replacingOccurrences(of: "{ext}", with: ext)
        }
        if !baseName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            copy.filename = baseName
        }
        return copy
    }

    private func enqueueSelected() async {
        let rawList = selectedLinksList
        guard !rawList.isEmpty else { return }
        let toAdd = rawList.enumerated().map { idx, item in applyRenameTemplate(item, index: idx + 1) }
        isEnqueueing = true
        defer { isEnqueueing = false }

        do {
            try await state.enqueueLinks(
                toAdd,
                sourcePage: mode == .webpage ? urlInput : sessionReferer,
                destinationDir: (customFolder ?? state.bookmarkManager.folderURL).path,
                startPaused: !startImmediately,
                autoCategorize: autoCategorize,
                passwordHints: detectedPasswords,
                cookies: sessionCookies,
                referer: sessionReferer
            )
            state.showToast(state.strings.addedCountToast(toAdd.count))
            dismiss()
        } catch {
            scanError = error.localizedDescription
        }
    }
}
