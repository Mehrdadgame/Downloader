import SwiftUI

public struct DownloadListView: View {
    @ObservedObject var state: AppState
    @State private var quickURL: String = ""

    private var s: L10n { state.strings }

    public var body: some View {
        if state.filteredItems.isEmpty {
            emptyState
        } else {
            ScrollView {
                LazyVStack(spacing: state.compactRows ? 6 : 10) {
                    ForEach(state.filteredItems) { item in
                        DownloadRowView(
                            item: item,
                            isSelected: state.selectedDownloadID == item.id,
                            compact: state.compactRows,
                            accent: state.accentTheme,
                            strings: s,
                            onSelect: { state.selectedDownloadID = item.id },
                            onPause: { state.pause(id: item.id) },
                            onResume: { state.resume(id: item.id) },
                            onRetry: { state.retry(id: item.id) },
                            onReveal: { state.revealInFinder(item) },
                            onOpen: { state.openFile(item) },
                            onExtract: { state.extractArchive(id: item.id) },
                            isExtracting: state.extractingIDs.contains(item.id),
                            onCopyURL: { state.copyToClipboard(item.url, feedback: s.copyURL) },
                            onRemove: { deleteFile in state.remove(id: item.id, deleteFile: deleteFile) }
                        )
                    }
                }
                .padding(14)
            }
        }
    }

    private var emptyState: some View {
        VStack(spacing: 18) {
            ZStack {
                Circle()
                    .fill(state.accentTheme.primaryColor.opacity(0.12))
                    .frame(width: 84, height: 84)
                Image(systemName: "arrow.down.doc.fill")
                    .font(.system(size: 36, weight: .semibold))
                    .foregroundStyle(state.accentTheme.diagonalGradient)
            }

            VStack(spacing: 6) {
                Text(s.emptyTitle)
                    .font(.title2.weight(.semibold))
                Text(s.emptySubtitle)
                    .font(.body)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 440)
            }

            HStack(spacing: 8) {
                Image(systemName: "link")
                    .foregroundStyle(.secondary)
                TextField(s.quickURLPlaceholder, text: $quickURL)
                    .textFieldStyle(.plain)
                    .environment(\.layoutDirection, .leftToRight)
                    .onSubmit { submitQuickURL() }

                Button(s.scanButton) {
                    submitQuickURL()
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .controlSize(.regular)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .frame(maxWidth: 500)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.12), lineWidth: 1)
            )
            .shadow(color: .black.opacity(0.06), radius: 10, y: 4)
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func submitQuickURL() {
        let trimmed = quickURL.trimmingCharacters(in: .whitespacesAndNewlines)
        state.openScanner(with: trimmed)
        quickURL = ""
    }
}

public struct DownloadRowView: View {
    let item: DownloadItem
    let isSelected: Bool
    let compact: Bool
    let accent: AccentTheme
    let strings: L10n
    let onSelect: () -> Void
    let onPause: () -> Void
    let onResume: () -> Void
    let onRetry: () -> Void
    let onReveal: () -> Void
    let onOpen: () -> Void
    let onExtract: () -> Void
    let isExtracting: Bool
    let onCopyURL: () -> Void
    let onRemove: (Bool) -> Void

    @State private var isHovering = false

    public var body: some View {
        HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: compact ? 8 : 11, style: .continuous)
                    .fill(item.category.tintColor.opacity(0.15))
                    .frame(width: compact ? 34 : 44, height: compact ? 34 : 44)
                Image(systemName: item.category.symbolName)
                    .font(.system(size: compact ? 15 : 19, weight: .semibold))
                    .foregroundStyle(item.category.tintColor)
            }

            VStack(alignment: .leading, spacing: compact ? 4 : 6) {
                HStack(spacing: 6) {
                    Text(item.filename)
                        .font(.system(size: compact ? 12.5 : 13.5, weight: .semibold))
                        .lineLimit(1)
                        .truncationMode(.middle)

                    if item.segments.count > 1 {
                        Label("\(item.segments.count)×", systemImage: "bolt.fill")
                            .font(.system(size: 9.5, weight: .bold).monospacedDigit())
                            .foregroundStyle(accent.primaryColor)
                            .padding(.horizontal, 5)
                            .padding(.vertical, 1.5)
                            .background(accent.primaryColor.opacity(0.12), in: Capsule())
                    }

                    if item.sha256 != nil {
                        Image(systemName: "checkmark.shield.fill")
                            .font(.caption2)
                            .foregroundStyle(.green)
                    }

                    Spacer(minLength: 4)

                    statusPill
                }

                // Segmented / smooth progress bar
                if item.status != .completed {
                    GeometryReader { geo in
                        ZStack(alignment: .leading) {
                            Capsule()
                                .fill(Color.primary.opacity(0.08))
                            Capsule()
                                .fill(progressFill)
                                .frame(width: max(0, geo.size.width * item.progressFraction))
                                .animation(.easeOut(duration: 0.25), value: item.progressFraction)
                        }
                    }
                    .frame(height: compact ? 4 : 5.5)
                }

                HStack(spacing: 10) {
                    Text(progressSummary)
                        .font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary)

                    if !item.hostName.isEmpty {
                        Text("• \(item.hostName)")
                            .font(.caption)
                            .foregroundStyle(.tertiary)
                            .lineLimit(1)
                    }

                    Spacer()

                    if item.status.isActive {
                        Text(ByteFormat.speed(item.speed_bps))
                            .font(.caption.monospacedDigit().weight(.semibold))
                            .foregroundStyle(accent.primaryColor)
                        if item.eta_seconds != nil {
                            Text("ETA \(ByteFormat.eta(item.eta_seconds))")
                                .font(.caption.monospacedDigit())
                                .foregroundStyle(.secondary)
                        }
                    } else if let err = item.error_message, item.status == .failed {
                        Text(err)
                            .font(.caption2)
                            .foregroundStyle(.red)
                            .lineLimit(1)
                            .frame(maxWidth: 260, alignment: .trailing)
                    }
                }
            }

            // Inline controls
            HStack(spacing: 4) {
                if item.status.isActive || item.status == .queued {
                    iconButton("pause.fill", help: strings.pause, action: onPause)
                } else if item.status == .paused {
                    iconButton("play.fill", help: strings.resume, action: onResume)
                } else if item.status == .failed || item.status == .canceled {
                    iconButton("arrow.clockwise", help: strings.retry, action: onRetry)
                } else if item.status == .completed {
                    if item.isExtractableArchive {
                        if isExtracting {
                            ProgressView().controlSize(.small).frame(width: 26, height: 26)
                        } else {
                            iconButton("archivebox.fill", help: strings.extractShort, action: onExtract)
                        }
                    }
                    iconButton("arrow.up.forward.square", help: strings.openFile, action: onOpen)
                }

                iconButton("folder", help: strings.revealInFinder, action: onReveal)
            }
            .opacity(isHovering || isSelected || item.status.isActive ? 1.0 : 0.45)
        }
        .padding(.horizontal, compact ? 10 : 14)
        .padding(.vertical, compact ? 8 : 11)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(isSelected ? accent.primaryColor.opacity(0.11) : Color(nsColor: .controlBackgroundColor).opacity(isHovering ? 0.95 : 0.72))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(isSelected ? accent.primaryColor.opacity(0.55) : Color.primary.opacity(0.07), lineWidth: isSelected ? 1.25 : 0.75)
        )
        .contentShape(Rectangle())
        .onTapGesture(perform: onSelect)
        .onHover { isHovering = $0 }
        .contextMenu {
            if item.status == .completed {
                Button(strings.openFile, action: onOpen)
                if item.isExtractableArchive {
                    Button(strings.extractToFolder, action: onExtract)
                }
            }
            Button(strings.revealInFinder, action: onReveal)
            Divider()
            if item.status.isActive || item.status == .queued {
                Button(strings.pause, action: onPause)
            } else if item.status == .paused {
                Button(strings.resume, action: onResume)
            } else if item.status == .failed || item.status == .canceled {
                Button(strings.retry, action: onRetry)
            }
            Button(strings.copyURL, action: onCopyURL)
            Divider()
            Button(strings.removeFromList) { onRemove(false) }
            Button(strings.deleteWithFile, role: .destructive) { onRemove(true) }
        }
    }

    private var statusPill: some View {
        Text(strings.statusName(item.status))
            .font(.system(size: 10, weight: .semibold))
            .foregroundStyle(item.status == .downloading ? accent.primaryColor : item.status.badgeColor)
            .padding(.horizontal, 7)
            .padding(.vertical, 2)
            .background(
                (item.status == .downloading ? accent.primaryColor : item.status.badgeColor).opacity(0.13),
                in: Capsule()
            )
    }

    private var progressFill: AnyShapeStyle {
        switch item.status {
        case .failed, .canceled: return AnyShapeStyle(Color.red)
        case .paused: return AnyShapeStyle(Color.orange)
        case .completed: return AnyShapeStyle(Color.green)
        default: return AnyShapeStyle(accent.gradient)
        }
    }

    private var progressSummary: String {
        if item.status == .completed {
            return ByteFormat.bytes(item.total_bytes ?? item.downloaded_bytes)
        }
        if let total = item.total_bytes, total > 0 {
            let pct = Int((item.progressFraction * 100).rounded())
            return "\(ByteFormat.bytes(item.downloaded_bytes)) / \(ByteFormat.bytes(total)) (\(pct)%)"
        }
        return ByteFormat.bytes(item.downloaded_bytes)
    }

    private func iconButton(_ systemName: String, help: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: systemName)
                .font(.system(size: 11.5, weight: .semibold))
                .frame(width: 26, height: 26)
                .background(Color.primary.opacity(0.06), in: Circle())
        }
        .buttonStyle(.plain)
        .help(help)
    }
}
