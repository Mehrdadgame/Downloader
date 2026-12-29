import Foundation

/// Free & open GitHub edition: every feature and full Rust engine speed are unlocked for everyone.
@MainActor
public final class StoreManager: ObservableObject {
    public let isPro: Bool = true
    public let maxAllowedConcurrent: Int = 10
    public let maxAllowedSegments: Int = 32
}
