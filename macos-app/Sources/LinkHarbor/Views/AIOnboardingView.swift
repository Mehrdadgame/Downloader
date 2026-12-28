import SwiftUI

public struct AIOnboardingView: View {
    @ObservedObject var state: AppState
    @Environment(\.dismiss) private var dismiss

    private var s: L10n { state.strings }

    public var body: some View {
        VStack(spacing: 18) {
            VStack(spacing: 10) {
                ZStack {
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .fill(state.accentTheme.diagonalGradient)
                        .frame(width: 60, height: 60)
                        .shadow(color: state.accentTheme.primaryColor.opacity(0.32), radius: 12, y: 5)
                    Image(systemName: "sparkles")
                        .font(.system(size: 26, weight: .bold))
                        .foregroundStyle(.white)
                }

                Text(s.wizardTitle)
                    .font(.title2.weight(.bold))

                Text(s.wizardSubtitle)
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 450)
            }

            VStack(spacing: 8) {
                ForEach(AIHarnessKind.allCases) { kind in
                    harnessRow(kind)
                }
            }

            if let msg = state.harnessConnector.statusMessage {
                Text(msg)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }

            Text(s.aiSecurityNote)
                .font(.caption2)
                .foregroundStyle(.tertiary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 460)

            HStack(spacing: 12) {
                Button(s.skipForNow) {
                    UserDefaults.standard.set(true, forKey: "lh.aiOnboardingShown")
                    dismiss()
                }
                .buttonStyle(.bordered)
                .controlSize(.large)

                Button(s.done) {
                    UserDefaults.standard.set(true, forKey: "lh.aiOnboardingShown")
                    dismiss()
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .controlSize(.large)
                .keyboardShortcut(.return, modifiers: [])
            }
        }
        .padding(26)
        .frame(width: 530)
        .tint(state.accentTheme.primaryColor)
        .preferredColorScheme(state.appearanceMode.colorScheme)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
        .onAppear {
            state.harnessConnector.refreshStatuses()
        }
    }

    private func harnessRow(_ kind: AIHarnessKind) -> some View {
        let isConnected = state.harnessConnector.connected.contains(kind)
        return HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill((isConnected ? Color.green : state.accentTheme.primaryColor).opacity(0.14))
                    .frame(width: 36, height: 36)
                Image(systemName: kind.iconName)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(isConnected ? .green : state.accentTheme.primaryColor)
            }

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(kind.displayName)
                        .font(.callout.weight(.semibold))
                    if isConnected {
                        Text(s.connectedBadge)
                            .font(.system(size: 9, weight: .bold))
                            .foregroundStyle(.green)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1.5)
                            .background(Color.green.opacity(0.15), in: Capsule())
                    }
                }
                Text(kind.shortDisplayPath)
                    .font(.system(size: 10, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .environment(\.layoutDirection, .leftToRight)
            }

            Spacer()

            if isConnected {
                Button(s.disconnectBtn) {
                    let res = state.harnessConnector.disconnect(kind)
                    handleOutcome(res, kind: kind, connected: false)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            } else {
                Button(s.connectBtn) {
                    let res = state.harnessConnector.connect(kind)
                    handleOutcome(res, kind: kind, connected: true)
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .controlSize(.small)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(isConnected ? Color.green.opacity(0.4) : Color.primary.opacity(0.08), lineWidth: 0.85)
        )
    }

    private func handleOutcome(_ res: HarnessConnectOutcome, kind: AIHarnessKind, connected: Bool) {
        switch res {
        case .connected(let path):
            let msg = connected ? "\(kind.displayName) ✓ (\(path))" : "\(kind.displayName) — \(s.disconnectedMsg)"
            state.harnessConnector.statusMessage = msg
            state.showToast(connected ? s.connectedBadge : s.disconnectedMsg)
        case .canceled:
            break
        case .failed(let err):
            state.harnessConnector.statusMessage = err
        }
    }
}
