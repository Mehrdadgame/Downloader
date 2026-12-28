import Foundation
import Network

/// Watches macOS network reachability via NWPathMonitor so retries pause cleanly offline and resume online.
@MainActor
public final class NetworkMonitor: ObservableObject {
    @Published public private(set) var isOnline: Bool = true
    public var onStatusChange: ((Bool) -> Void)?

    private let monitor = NWPathMonitor()
    private let queue = DispatchQueue(label: "com.linkharbor.network-monitor")

    public init() {
        monitor.pathUpdateHandler = { [weak self] path in
            let online = path.status == .satisfied
            Task { @MainActor [weak self] in
                guard let self else { return }
                let changed = self.isOnline != online
                self.isOnline = online
                if changed {
                    self.onStatusChange?(online)
                }
            }
        }
        monitor.start(queue: queue)
    }

    deinit {
        monitor.cancel()
    }
}
