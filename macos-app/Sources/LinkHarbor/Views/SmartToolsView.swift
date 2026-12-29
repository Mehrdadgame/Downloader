import AppKit
import SwiftUI

public struct SmartToolsView: View {
    @ObservedObject var state: AppState
    @Environment(\.dismiss) private var dismiss

    @State private var tab: Int = 0
    @State private var toolStatus = RustBridge.toolStatus()

    // Hugging Face state
    @State private var hfRepo = ""
    @State private var hfMirror = ""
    @State private var hfToken = ""
    @State private var hfInfo: HfModelInfo?
    @State private var hfSelected: Set<String> = []
    @State private var hfLoading = false
    @State private var hfError: String?

    // Torrent state
    @State private var torrentInput = ""
    @State private var torrentMeta: TorrentMetadata?
    @State private var torrentError: String?

    // Video / yt-dlp state
    @State private var mediaURL = ""
    @State private var mediaInfo: MediaProbeResult?
    @State private var selectedFormatID = ""
    @State private var audioOnly = false
    @State private var mediaLoading = false
    @State private var mediaError: String?

    private var s: L10n { state.strings }

    public var body: some View {
        VStack(spacing: 14) {
            HStack {
                Text("Smart Sources")
                    .font(.headline)
                Spacer()
                Picker("", selection: $tab) {
                    Text("Hugging Face").tag(0)
                    Text("Torrent / Magnet").tag(1)
                    Text("Video / Audio").tag(2)
                }
                .pickerStyle(.segmented)
                .frame(width: 360)
                Spacer()
                Button { dismiss() } label: {
                    Image(systemName: "xmark.circle.fill")
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.plain)
            }

            Divider()

            Group {
                if tab == 0 { hfTab }
                else if tab == 1 { torrentTab }
                else { mediaTab }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .padding(20)
        .frame(width: 680, height: 500)
        .tint(state.accentTheme.primaryColor)
        .preferredColorScheme(state.appearanceMode.colorScheme)
        .onAppear { toolStatus = RustBridge.toolStatus() }
    }

    private var hfTab: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Download AI models (GGUF, Safetensors) with automatic LFS SHA-256 verification.")
                .font(.caption)
                .foregroundStyle(.secondary)

            HStack(spacing: 8) {
                TextField("Qwen/Qwen3-8B or https://huggingface.co/...", text: $hfRepo)
                    .textFieldStyle(.roundedBorder)
                Button(hfLoading ? "Loading…" : "Fetch Files") {
                    Task { await fetchHF() }
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .disabled(hfLoading || hfRepo.trimmingCharacters(in: .whitespaces).isEmpty)
            }

            HStack(spacing: 8) {
                TextField("Optional mirror (e.g. https://hf-mirror.com)", text: $hfMirror)
                    .textFieldStyle(.roundedBorder)
                SecureField("Optional HF token (gated models)", text: $hfToken)
                    .textFieldStyle(.roundedBorder)
            }

            if let err = hfError {
                Text(err).font(.caption).foregroundStyle(.red)
            }

            if let info = hfInfo {
                Text("\(info.repo_id) (\(info.revision)) — \(info.files.count) files")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)

                ScrollView {
                    LazyVStack(spacing: 6) {
                        ForEach(info.files) { f in
                            let on = hfSelected.contains(f.path)
                            HStack(spacing: 10) {
                                Toggle("", isOn: Binding(
                                    get: { on },
                                    set: { val in
                                        if val { hfSelected.insert(f.path) }
                                        else { hfSelected.remove(f.path) }
                                    }
                                ))
                                .labelsHidden()
                                VStack(alignment: .leading, spacing: 2) {
                                    HStack(spacing: 6) {
                                        Text(f.filename).font(.caption.weight(.semibold)).lineLimit(1)
                                        if let q = f.quant_label {
                                            Text(q)
                                                .font(.system(size: 9, weight: .bold))
                                                .padding(.horizontal, 5).padding(.vertical, 1)
                                                .background(state.accentTheme.primaryColor.opacity(0.18), in: Capsule())
                                        }
                                        if f.sha256 != nil {
                                            Text("SHA-256")
                                                .font(.system(size: 9, weight: .bold))
                                                .foregroundStyle(.green)
                                        }
                                    }
                                    Text(f.path).font(.system(size: 9.5, design: .monospaced)).foregroundStyle(.secondary).lineLimit(1)
                                }
                                Spacer()
                                Text(ByteFormat.bytes(f.size_bytes, persianDigits: s.isFA))
                                    .font(.caption2.monospacedDigit())
                                    .foregroundStyle(.secondary)
                            }
                            .padding(.horizontal, 10).padding(.vertical, 6)
                            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 8))
                        }
                    }
                }

                HStack {
                    Button("Select GGUF") {
                        hfSelected = Set(info.files.filter(\.is_gguf).map(\.path))
                    }
                    .controlSize(.small)
                    Spacer()
                    Button("Download Selected (\(hfSelected.count))") {
                        let chosen = info.files.filter { hfSelected.contains($0.path) }
                        if !chosen.isEmpty {
                            state.enqueueHfFiles(chosen, repoID: info.repo_id, token: hfToken)
                            dismiss()
                        }
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(state.accentTheme.primaryColor)
                    .disabled(hfSelected.isEmpty)
                }
            }
        }
    }

    private var torrentTab: some View {
        VStack(alignment: .leading, spacing: 10) {
            if !toolStatus.aria2c {
                HStack(spacing: 8) {
                    Image(systemName: "info.circle.fill").foregroundStyle(.orange)
                    Text("Parsing works natively in Rust. To download torrents/magnets, install aria2:")
                        .font(.caption)
                    Spacer()
                    Button("Copy: brew install aria2") {
                        state.copyToClipboard("brew install aria2", feedback: "Copied")
                    }
                    .controlSize(.small)
                }
                .padding(8)
                .background(Color.orange.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
            }

            HStack(spacing: 8) {
                TextField("magnet:?xt=urn:btih:... or path to .torrent", text: $torrentInput)
                    .textFieldStyle(.roundedBorder)
                Button("Browse .torrent") {
                    let panel = NSOpenPanel()
                    panel.allowedContentTypes = [.init(filenameExtension: "torrent") ?? .data]
                    panel.canChooseFiles = true
                    panel.canChooseDirectories = false
                    if panel.runModal() == .OK, let url = panel.url {
                        torrentInput = url.path
                        parseTorrentInput()
                    }
                }
                Button("Inspect") { parseTorrentInput() }
                    .buttonStyle(.bordered)
            }

            if let err = torrentError {
                Text(err).font(.caption).foregroundStyle(.red)
            }

            if let meta = torrentMeta {
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text(meta.name).font(.callout.weight(.semibold))
                        Spacer()
                        if meta.total_bytes > 0 {
                            Text(ByteFormat.bytes(meta.total_bytes, persianDigits: s.isFA))
                                .font(.caption.monospacedDigit())
                        }
                    }
                    if let ih = meta.info_hash {
                        Text("Info-Hash: \(ih)").font(.system(size: 10, design: .monospaced)).foregroundStyle(.secondary)
                    }
                    Text("\(meta.trackers.count) tracker(s) • \(meta.files.count) file(s)")
                        .font(.caption).foregroundStyle(.secondary)
                }
                .padding(10)
                .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10))

                if !meta.files.isEmpty {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 4) {
                            ForEach(meta.files) { f in
                                HStack {
                                    Text(f.path).font(.system(size: 11, design: .monospaced)).lineLimit(1)
                                    Spacer()
                                    Text(ByteFormat.bytes(f.size_bytes, persianDigits: s.isFA))
                                        .font(.caption2.monospacedDigit()).foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }

                HStack {
                    Spacer()
                    Button("Start Torrent Download") {
                        state.enqueueTorrent(source: torrentInput.trimmingCharacters(in: .whitespaces))
                        dismiss()
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(state.accentTheme.primaryColor)
                    .disabled(!meta.aria2c_available)
                }
            }
        }
    }

    private var mediaTab: some View {
        VStack(alignment: .leading, spacing: 10) {
            if !toolStatus.ytdlp {
                HStack(spacing: 8) {
                    Image(systemName: "info.circle.fill").foregroundStyle(.orange)
                    Text("Video/audio downloads from 1,800+ sites use yt-dlp (+ ffmpeg):")
                        .font(.caption)
                    Spacer()
                    Button("Copy: brew install yt-dlp") {
                        state.copyToClipboard("brew install yt-dlp", feedback: "Copied")
                    }
                    .controlSize(.small)
                }
                .padding(8)
                .background(Color.orange.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
            }

            HStack(spacing: 8) {
                TextField("https://www.youtube.com/watch?v=...", text: $mediaURL)
                    .textFieldStyle(.roundedBorder)
                Button(mediaLoading ? "Loading…" : "Fetch Formats") {
                    Task { await probeMedia() }
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .disabled(mediaLoading || mediaURL.trimmingCharacters(in: .whitespaces).isEmpty)
            }

            Toggle("Extract audio only (MP3)", isOn: $audioOnly)

            if let err = mediaError {
                Text(err).font(.caption).foregroundStyle(.red)
            }

            if let info = mediaInfo {
                Text(info.title).font(.callout.weight(.semibold))
                if !audioOnly {
                    Picker("Quality / Format", selection: $selectedFormatID) {
                        Text("Best available").tag("")
                        ForEach(info.formats.filter(\.has_video).suffix(12).reversed()) { f in
                            Text("\(f.resolution) (\(f.ext))").tag(f.format_id)
                        }
                    }
                }
                Spacer()
                HStack {
                    Spacer()
                    Button("Download Media") {
                        state.enqueueMedia(
                            url: info.url,
                            title: info.title,
                            formatID: audioOnly || selectedFormatID.isEmpty ? nil : selectedFormatID,
                            audioOnly: audioOnly
                        )
                        dismiss()
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(state.accentTheme.primaryColor)
                }
            }
        }
    }

    private func fetchHF() async {
        hfLoading = true
        hfError = nil
        defer { hfLoading = false }
        do {
            let info = try await state.fetchHfModel(
                repo: hfRepo,
                mirror: hfMirror.trimmingCharacters(in: .whitespaces).isEmpty ? nil : hfMirror,
                token: hfToken.trimmingCharacters(in: .whitespaces).isEmpty ? nil : hfToken
            )
            hfInfo = info
            hfSelected = Set(info.files.filter(\.is_gguf).prefix(1).map(\.path))
        } catch {
            hfError = error.localizedDescription
        }
    }

    private func parseTorrentInput() {
        torrentError = nil
        do {
            torrentMeta = try RustBridge.parseTorrent(source: torrentInput.trimmingCharacters(in: .whitespaces))
        } catch {
            torrentError = error.localizedDescription
            torrentMeta = nil
        }
    }

    private func probeMedia() async {
        mediaLoading = true
        mediaError = nil
        defer { mediaLoading = false }
        let url = mediaURL.trimmingCharacters(in: .whitespaces)
        do {
            let info = try await Task.detached(priority: .userInitiated) {
                try RustBridge.probeMedia(url: url)
            }.value
            mediaInfo = info
            selectedFormatID = ""
        } catch {
            mediaError = error.localizedDescription
        }
    }
}
