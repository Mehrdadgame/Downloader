import AppKit
import SwiftUI

public struct PaywallView: View {
    @ObservedObject var state: AppState
    @Environment(\.dismiss) private var dismiss

    private var s: L10n { state.strings }

    public var body: some View {
        VStack(spacing: 18) {
            VStack(spacing: 10) {
                ZStack {
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .fill(state.accentTheme.diagonalGradient)
                        .frame(width: 64, height: 64)
                        .shadow(color: state.accentTheme.primaryColor.opacity(0.32), radius: 14, y: 6)
                    Image(systemName: "heart.fill")
                        .font(.system(size: 27, weight: .bold))
                        .foregroundStyle(.white)
                }

                Text(s.supportTitle)
                    .font(.title2.weight(.bold))

                Text(s.supportSubtitle)
                    .font(.callout)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 420)
            }

            VStack(spacing: 8) {
                if !DonationLinks.githubRepo.isEmpty {
                    linkButton(
                        title: s.starOnGitHub,
                        subtitle: DonationLinks.githubRepo,
                        icon: "star.fill",
                        tint: .orange,
                        url: DonationLinks.githubRepo
                    )
                }
                if !DonationLinks.githubSponsors.isEmpty {
                    linkButton(
                        title: "GitHub Sponsors",
                        subtitle: DonationLinks.githubSponsors,
                        icon: "heart.circle.fill",
                        tint: .pink,
                        url: DonationLinks.githubSponsors
                    )
                }
                if !DonationLinks.buyMeACoffee.isEmpty {
                    linkButton(
                        title: "Buy Me a Coffee",
                        subtitle: DonationLinks.buyMeACoffee,
                        icon: "cup.and.saucer.fill",
                        tint: .brown,
                        url: DonationLinks.buyMeACoffee
                    )
                }
                if !DonationLinks.koFi.isEmpty {
                    linkButton(
                        title: "Ko-fi",
                        subtitle: DonationLinks.koFi,
                        icon: "gift.fill",
                        tint: .teal,
                        url: DonationLinks.koFi
                    )
                }
                if !DonationLinks.customIranLink.isEmpty {
                    linkButton(
                        title: s.localSupportLink,
                        subtitle: DonationLinks.customIranLink,
                        icon: "creditcard.fill",
                        tint: state.accentTheme.primaryColor,
                        url: DonationLinks.customIranLink
                    )
                }
                if !DonationLinks.cryptoWallets.isEmpty {
                    VStack(spacing: 7) {
                        ForEach(DonationLinks.cryptoWallets) { wallet in
                            walletRow(wallet)
                        }
                    }
                }
            }

            Text(s.openSourceCredits)
                .font(.caption2)
                .foregroundStyle(.tertiary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 420)

            Button(s.close) { dismiss() }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .controlSize(.large)
                .keyboardShortcut(.escape, modifiers: [])
        }
        .padding(26)
        .frame(width: 480)
        .tint(state.accentTheme.primaryColor)
        .preferredColorScheme(state.appearanceMode.colorScheme)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
    }

    private func walletRow(_ wallet: CryptoWallet) -> some View {
        Button {
            state.copyToClipboard(wallet.address, feedback: "\(wallet.network) — \(s.copiedToast)")
        } label: {
            HStack(spacing: 10) {
                Image(systemName: "wallet.pass.fill")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(walletColor(wallet.id))
                    .frame(width: 24)
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Text(wallet.network)
                            .font(.callout.weight(.semibold))
                            .foregroundStyle(.primary)
                        Text(wallet.badge)
                            .font(.system(size: 9, weight: .bold))
                            .foregroundStyle(walletColor(wallet.id))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1.5)
                            .background(walletColor(wallet.id).opacity(0.13), in: Capsule())
                    }
                    Text(wallet.address)
                        .font(.system(size: 10.5, design: .monospaced))
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .environment(\.layoutDirection, .leftToRight)
                }
                Spacer()
                Image(systemName: "doc.on.doc")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, 11)
            .padding(.vertical, 9)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 11, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75)
            )
        }
        .buttonStyle(.plain)
    }

    private func walletColor(_ id: String) -> Color {
        switch id {
        case "polygon": return Color(red: 0.51, green: 0.28, blue: 0.90)
        case "solana": return Color(red: 0.08, green: 0.75, blue: 0.58)
        case "bnb": return Color(red: 0.92, green: 0.68, blue: 0.05)
        case "base": return Color(red: 0.05, green: 0.35, blue: 0.96)
        default: return state.accentTheme.primaryColor
        }
    }

    private func linkButton(title: String, subtitle: String, icon: String, tint: Color, url: String) -> some View {
        Button {
            if let u = URL(string: url) {
                NSWorkspace.shared.open(u)
            }
        } label: {
            HStack(spacing: 11) {
                Image(systemName: icon)
                    .font(.title3)
                    .foregroundStyle(tint)
                    .frame(width: 24)
                VStack(alignment: .leading, spacing: 1) {
                    Text(title)
                        .font(.callout.weight(.semibold))
                        .foregroundStyle(.primary)
                    Text(subtitle)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .environment(\.layoutDirection, .leftToRight)
                }
                Spacer()
                Image(systemName: "arrow.up.right")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
            }
            .padding(10)
            .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 11, style: .continuous).strokeBorder(Color.primary.opacity(0.08), lineWidth: 0.75))
        }
        .buttonStyle(.plain)
    }
}
