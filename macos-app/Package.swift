// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "LinkHarbor",
    defaultLocalization: "en",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .executable(name: "LinkHarbor", targets: ["LinkHarbor"])
    ],
    targets: [
        .systemLibrary(
            name: "CLinkHarborCore",
            path: "CLangBridge"
        ),
        .executableTarget(
            name: "LinkHarbor",
            dependencies: ["CLinkHarborCore"],
            path: "Sources/LinkHarbor",
            linkerSettings: [
                .unsafeFlags([
                    "-L../rust-core/target/release",
                    "-llinkharbor_core"
                ]),
                .linkedFramework("Security"),
                .linkedFramework("CoreFoundation"),
                .linkedFramework("SystemConfiguration"),
                .linkedFramework("StoreKit"),
                .linkedFramework("UserNotifications"),
                .linkedFramework("AppKit"),
                .linkedFramework("WebKit"),
                .linkedFramework("Network"),
                .linkedFramework("QuickLookUI"),
                .linkedLibrary("resolv"),
                .linkedLibrary("iconv"),
                .linkedLibrary("c++")
            ]
        )
    ]
)
