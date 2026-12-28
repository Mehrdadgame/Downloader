import SwiftUI

public struct SidebarView: View {
    @ObservedObject var state: AppState

    private var s: L10n { state.strings }

    public var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(s.library)
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, 12)
                            .padding(.bottom, 2)

                        sidebarRow(title: s.allDownloads, icon: "tray.full.fill", color: state.accentTheme.primaryColor, count: state.snapshot.items.count, filter: .all)
                        sidebarRow(title: s.active, icon: "arrow.down.circle.fill", color: .blue, count: state.snapshot.active_count, filter: .active)
                        sidebarRow(title: s.queued, icon: "clock.fill", color: .secondary, count: state.snapshot.queued_count, filter: .queued)
                        sidebarRow(title: s.paused, icon: "pause.circle.fill", color: .orange, count: state.snapshot.paused_count, filter: .paused)
                        sidebarRow(title: s.completed, icon: "checkmark.circle.fill", color: .green, count: state.snapshot.completed_count, filter: .completed)
                        sidebarRow(title: s.failed, icon: "exclamationmark.triangle.fill", color: .red, count: state.snapshot.failed_count, filter: .failed)
                    }

                    VStack(alignment: .leading, spacing: 2) {
                        Text(s.categories)
                            .font(.caption2.weight(.semibold))
                            .foregroundStyle(.secondary)
                            .padding(.horizontal, 12)
                            .padding(.bottom, 2)

                        ForEach(FileCategory.allCases) { cat in
                            sidebarRow(
                                title: s.categoryName(cat),
                                icon: cat.symbolName,
                                color: cat.tintColor,
                                count: state.categoryCount(cat),
                                filter: .category(cat)
                            )
                        }
                    }
                }
                .padding(.top, 12)
                .padding(.horizontal, 8)
                .padding(.bottom, 8)
            }

            Divider()

            VStack(spacing: 8) {
                BandwidthCard(
                    title: s.liveBandwidth,
                    speedBps: state.snapshot.global_speed_bps,
                    totalBytes: state.snapshot.total_downloaded_bytes,
                    totalLabel: s.totalSaved,
                    limitBps: state.snapshot.config.speed_limit_bps,
                    unlimitedLabel: s.unlimited,
                    history: state.speedHistory,
                    accent: state.accentTheme,
                    persianDigits: s.isFA
                )

                supportCard
            }
            .padding(10)
        }
    }

    private func sidebarRow(title: String, icon: String, color: Color, count: Int, filter: SidebarFilter) -> some View {
        let selected = state.selectedFilter == filter
        return Button {
            state.selectedFilter = filter
        } label: {
            HStack(spacing: 8) {
                Image(systemName: icon)
                    .font(.system(size: 12.5, weight: .semibold))
                    .foregroundStyle(color)
                    .frame(width: 18)
                Text(title)
                    .font(.system(size: 12.5, weight: selected ? .semibold : .regular))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                Spacer()
                if count > 0 {
                    Text("\(count)")
                        .font(.caption2.monospacedDigit().weight(.semibold))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 1.5)
                        .background(Color.primary.opacity(0.08), in: Capsule())
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(selected ? Color.primary.opacity(0.10) : Color.clear, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    private var supportCard: some View {
        Button {
            state.showPaywallSheet = true
        } label: {
            HStack(spacing: 9) {
                ZStack {
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(state.accentTheme.diagonalGradient)
                        .frame(width: 26, height: 26)
                    Image(systemName: "heart.fill")
                        .font(.system(size: 12, weight: .bold))
                        .foregroundStyle(.white)
                }
                VStack(alignment: .leading, spacing: 1) {
                    Text(s.supportCardTitle)
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                    Text(s.supportCardSubtitle)
                        .font(.system(size: 9.5))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
                Spacer()
                Image(systemName: "arrow.up.right")
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.secondary)
            }
            .padding(7)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75)
            )
        }
        .buttonStyle(.plain)
    }
}

public struct BandwidthCard: View {
    let title: String
    let speedBps: Double
    let totalBytes: UInt64
    let totalLabel: String
    let limitBps: UInt64
    let unlimitedLabel: String
    let history: [Double]
    let accent: AccentTheme
    let persianDigits: Bool

    public var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack {
                Text(title)
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.secondary)
                Spacer()
                Text(limitBps > 0 ? ByteFormat.speed(Double(limitBps), persianDigits: persianDigits) : unlimitedLabel)
                    .font(.system(size: 9, weight: .medium))
                    .foregroundStyle(.secondary)
            }

            Text(ByteFormat.speed(speedBps, persianDigits: persianDigits))
                .font(.system(size: 15, weight: .bold, design: .rounded).monospacedDigit())
                .foregroundStyle(speedBps > 1 ? accent.primaryColor : .primary)

            SparklineView(values: history, accent: accent)
                .frame(height: 26)

            HStack {
                Text(totalLabel)
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                Spacer()
                Text(ByteFormat.bytes(totalBytes, persianDigits: persianDigits))
                    .font(.caption2.monospacedDigit().weight(.medium))
                    .foregroundStyle(.secondary)
            }
        }
        .padding(9)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75)
        )
    }
}

public struct SparklineView: View {
    let values: [Double]
    let accent: AccentTheme

    public var body: some View {
        GeometryReader { geo in
            let maxVal = max(values.max() ?? 1, 1024)
            let count = max(values.count, 2)
            let w = geo.size.width
            let h = geo.size.height

            let points: [CGPoint] = values.enumerated().map { idx, val in
                let x = (CGFloat(idx) / CGFloat(count - 1)) * w
                let normalized = CGFloat(min(1, max(0, val / maxVal)))
                let y = h - normalized * (h - 3) - 1.5
                return CGPoint(x: x, y: y)
            }

            ZStack {
                Path { path in
                    guard let first = points.first, let last = points.last else { return }
                    path.move(to: CGPoint(x: first.x, y: h))
                    for pt in points { path.addLine(to: pt) }
                    path.addLine(to: CGPoint(x: last.x, y: h))
                    path.closeSubpath()
                }
                .fill(
                    LinearGradient(
                        colors: [accent.primaryColor.opacity(0.32), accent.primaryColor.opacity(0.02)],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                )

                Path { path in
                    guard let first = points.first else { return }
                    path.move(to: first)
                    for pt in points.dropFirst() { path.addLine(to: pt) }
                }
                .stroke(accent.primaryColor, style: StrokeStyle(lineWidth: 1.75, lineCap: .round, lineJoin: .round))
            }
        }
    }
}
