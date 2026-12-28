import SwiftUI

public struct InspectorView: View {
    @ObservedObject var state: AppState
    @State private var manualPassword: String = ""
    @State private var customExtractFolder: String?
    @State private var showPasswordPlain = false
    private var s: L10n { state.strings }

    public var body: some View {
        if let item = state.selectedItem {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    headerCard(item)

                    if !item.segments.isEmpty {
                        segmentsSection(item)
                    }

                    metadataSection(item)

                    checksumSection(item)

                    if item.status == .completed && item.isExtractableArchive {
                        archiveSection(item)
                    }

                    if let err = item.error_message, item.status == .failed {
                        VStack(alignment: .leading, spacing: 4) {
                            Label(s.errorLabel, systemImage: "exclamationmark.triangle.fill")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(.red)
                            Text(err)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .textSelection(.enabled)
                        }
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color.red.opacity(0.08), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    }

                    actionsBar(item)
                }
                .padding(14)
            }
            .frame(minWidth: 260, idealWidth: 295, maxWidth: 360)
        } else {
            VStack(spacing: 10) {
                Image(systemName: "sidebar.right")
                    .font(.largeTitle)
                    .foregroundStyle(.tertiary)
                Text(s.selectAnItem)
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .padding(24)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .frame(minWidth: 260, idealWidth: 295)
        }
    }

    private func headerCard(_ item: DownloadItem) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                ZStack {
                    RoundedRectangle(cornerRadius: 11, style: .continuous)
                        .fill(item.category.tintColor.opacity(0.16))
                        .frame(width: 44, height: 44)
                    Image(systemName: item.category.symbolName)
                        .font(.system(size: 19, weight: .semibold))
                        .foregroundStyle(item.category.tintColor)
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(item.filename)
                        .font(.subheadline.weight(.semibold))
                        .lineLimit(2)
                        .textSelection(.enabled)
                    Text("\(s.categoryName(item.category)) • \(s.statusName(item.status))")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }

            if let total = item.total_bytes, total > 0 {
                ProgressView(value: item.progressFraction)
                    .tint(state.accentTheme.primaryColor)
                HStack {
                    Text("\(ByteFormat.bytes(item.downloaded_bytes, persianDigits: s.isFA)) / \(ByteFormat.bytes(total, persianDigits: s.isFA))")
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)
                    Spacer()
                    Text("\(Int((item.progressFraction * 100).rounded()))%")
                        .font(.caption.monospacedDigit().weight(.semibold))
                }
            }

            if let c = item.cookies, !c.isEmpty {
                Label(s.browserSessionBadge, systemImage: "lock.shield.fill")
                    .font(.system(size: 10, weight: .semibold))
                    .foregroundStyle(state.accentTheme.primaryColor)
            }
        }
        .padding(12)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75))
    }

    private func segmentsSection(_ item: DownloadItem) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Label(s.segmentsTitle, systemImage: "bolt.horizontal.fill")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                Spacer()
                Text("\(item.segments.count)")
                    .font(.caption2.monospacedDigit().weight(.bold))
                    .foregroundStyle(state.accentTheme.primaryColor)
            }

            let columns = [GridItem(.adaptive(minimum: 54), spacing: 6)]
            LazyVGrid(columns: columns, spacing: 6) {
                ForEach(item.segments) { seg in
                    VStack(alignment: .leading, spacing: 3) {
                        GeometryReader { geo in
                            ZStack(alignment: .leading) {
                                RoundedRectangle(cornerRadius: 3)
                                    .fill(Color.primary.opacity(0.10))
                                RoundedRectangle(cornerRadius: 3)
                                    .fill(seg.completed ? AnyShapeStyle(Color.green) : AnyShapeStyle(state.accentTheme.gradient))
                                    .frame(width: max(0, geo.size.width * seg.fraction))
                            }
                        }
                        .frame(height: 8)
                        HStack {
                            Text("#\(seg.index + 1)")
                                .font(.system(size: 9, weight: .semibold).monospacedDigit())
                                .foregroundStyle(.secondary)
                            Spacer()
                            Text("\(Int((seg.fraction * 100).rounded()))%")
                                .font(.system(size: 9).monospacedDigit())
                                .foregroundStyle(.tertiary)
                        }
                    }
                }
            }
        }
        .padding(12)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75))
    }

    private func metadataSection(_ item: DownloadItem) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            infoRow(label: s.sourceURL, value: item.url, ltr: true)
            if let final = item.final_url, final != item.url {
                infoRow(label: s.finalURL, value: final, ltr: true)
            }
            if let src = item.source_page, !src.isEmpty {
                infoRow(label: s.sourcePage, value: src, ltr: true)
            }
            infoRow(label: s.saveLocation, value: item.save_path, ltr: true)
            if let mime = item.content_type, !mime.isEmpty {
                infoRow(label: s.fileType, value: mime, ltr: true)
            }
        }
        .padding(12)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75))
    }

    private func checksumSection(_ item: DownloadItem) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Label(s.integritySHA, systemImage: "checkmark.shield.fill")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)

            if let hash = item.sha256 {
                Text(hash)
                    .font(.system(size: 10.5, design: .monospaced))
                    .textSelection(.enabled)
                    .lineLimit(3)
                    .environment(\.layoutDirection, .leftToRight)
                Button {
                    state.copyToClipboard(hash, feedback: s.shaCopied)
                } label: {
                    Label("Copy SHA-256", systemImage: "doc.on.doc")
                        .font(.caption)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            } else if item.status == .completed {
                Button {
                    state.verifySHA256(id: item.id)
                } label: {
                    Label(s.verifySHA, systemImage: "shield.lefthalf.filled")
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            } else {
                Text("—")
                    .font(.caption)
                    .foregroundStyle(.tertiary)
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75))
    }

    private func archiveSection(_ item: DownloadItem) -> some View {
        let isExtracting = state.extractingIDs.contains(item.id)
        let lastRes = state.extractResults[item.id]
        let hints = item.password_hints ?? []

        return VStack(alignment: .leading, spacing: 9) {
            Label(s.archiveSection, systemImage: "archivebox.fill")
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)

            if !hints.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    Text(s.detectedPasswordLabel)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 5) {
                            ForEach(hints, id: \.self) { h in
                                Button(h) { manualPassword = h }
                                    .font(.caption2.monospaced())
                                    .buttonStyle(.bordered)
                                    .controlSize(.mini)
                                    .environment(\.layoutDirection, .leftToRight)
                            }
                        }
                    }
                }
            }

            HStack(spacing: 6) {
                Group {
                    if showPasswordPlain {
                        TextField(s.manualPasswordPlaceholder, text: $manualPassword)
                    } else {
                        SecureField(s.manualPasswordPlaceholder, text: $manualPassword)
                    }
                }
                .textFieldStyle(.roundedBorder)
                .font(.caption)
                .environment(\.layoutDirection, .leftToRight)

                Button { showPasswordPlain.toggle() } label: {
                    Image(systemName: showPasswordPlain ? "eye.slash" : "eye")
                        .font(.caption)
                }
                .buttonStyle(.plain)
                .foregroundStyle(.secondary)
            }

            HStack(spacing: 6) {
                Button {
                    if let folder = state.pickFolder() {
                        customExtractFolder = folder.path
                    }
                } label: {
                    Label(
                        customExtractFolder.map { URL(fileURLWithPath: $0).lastPathComponent } ?? s.chooseFolder,
                        systemImage: "folder"
                    )
                    .font(.caption)
                    .lineLimit(1)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)

                Button {
                    state.extractArchive(
                        id: item.id,
                        destinationDir: customExtractFolder,
                        password: manualPassword.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : manualPassword
                    )
                } label: {
                    HStack(spacing: 5) {
                        if isExtracting { ProgressView().controlSize(.small) }
                        Text(isExtracting ? s.extracting : s.extractToFolder)
                    }
                    .font(.caption.weight(.semibold))
                    .frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .controlSize(.small)
                .disabled(isExtracting)
            }

            if let extracted = item.extracted_path ?? lastRes?.extracted_path {
                Button {
                    state.openPathInFinder(extracted)
                } label: {
                    Label(s.openExtractedFolder, systemImage: "folder.fill.badge.plus")
                        .font(.caption)
                }
                .buttonStyle(.borderless)
                .foregroundStyle(.green)
            } else if let res = lastRes, !res.success {
                Text(res.needs_password ? s.passwordNeededMsg : (res.message ?? ""))
                    .font(.caption2)
                    .foregroundStyle(res.needs_password ? .orange : .red)
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75))
    }

    private func actionsBar(_ item: DownloadItem) -> some View {
        VStack(spacing: 8) {
            if item.status == .completed {
                Button {
                    state.previewWithQuickLook(item)
                } label: {
                    Label(s.quickLook, systemImage: "eye")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.regular)
            } else if item.status == .failed || item.status == .paused {
                Button {
                    state.refreshLinkTarget = item
                } label: {
                    Label(s.refreshLink, systemImage: "link.badge.plus")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.regular)
            }

            HStack(spacing: 8) {
                Button {
                    state.revealInFinder(item)
                } label: {
                    Label(s.revealInFinder, systemImage: "folder")
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .controlSize(.regular)

                Button(role: .destructive) {
                    state.remove(id: item.id, deleteFile: false)
                } label: {
                    Image(systemName: "trash")
                }
                .buttonStyle(.bordered)
                .controlSize(.regular)
                .help(s.removeFromList)
            }
        }
    }

    private func infoRow(label: String, value: String, ltr: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label)
                .font(.caption2.weight(.semibold))
                .foregroundStyle(.secondary)
            Text(value)
                .font(.caption)
                .lineLimit(3)
                .truncationMode(.middle)
                .textSelection(.enabled)
                .environment(\.layoutDirection, ltr ? .leftToRight : (s.isRTL ? .rightToLeft : .leftToRight))
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
