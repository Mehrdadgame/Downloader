import Foundation

public struct CryptoWallet: Identifiable, Sendable {
    public let id: String
    public let network: String
    public let badge: String
    public let address: String
}

/// Central place to customize your GitHub repository & donation links.
/// Any empty string URL is automatically hidden in the Support window.
public enum DonationLinks {
    public static let githubRepo = ""       // e.g. "https://github.com/YOUR_USERNAME/LinkHarbor"
    public static let githubSponsors = ""   // e.g. "https://github.com/sponsors/YOUR_USERNAME"
    public static let buyMeACoffee = ""     // e.g. "https://buymeacoffee.com/YOUR_USERNAME"
    public static let koFi = ""             // e.g. "https://ko-fi.com/YOUR_USERNAME"
    public static let customIranLink = ""   // e.g. ZarinPal / Darameto / PayPing URL

    public static let cryptoWallets: [CryptoWallet] = [
        CryptoWallet(
            id: "polygon",
            network: "Polygon",
            badge: "POL / USDT / USDC",
            address: "0x64540263889301A16704e671043613B48308ce4D"
        ),
        CryptoWallet(
            id: "solana",
            network: "Solana",
            badge: "SOL / USDC / USDT",
            address: "FErnPm7WKahuk4dL7WnUFvi33gzW4gaxedJnBZBhcyVs"
        ),
        CryptoWallet(
            id: "bnb",
            network: "BNB Smart Chain",
            badge: "BEP-20",
            address: "0x64540263889301A16704e671043613B48308ce4D"
        ),
        CryptoWallet(
            id: "base",
            network: "Base",
            badge: "ETH / USDC",
            address: "0x64540263889301A16704e671043613B48308ce4D"
        )
    ]
}
