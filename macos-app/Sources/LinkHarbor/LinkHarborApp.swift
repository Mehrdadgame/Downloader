import AppKit
import SwiftUI

final class AppDelegate: NSObject, NSApplicationDelegate {
    var onTerminate: (() -> Void)?

    func applicationWillTerminate(_ notification: Notification) {
        onTerminate?()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }
}

@main
struct LinkHarborApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @StateObject private var state = AppState()

    var body: some Scene {
        WindowGroup(id: "main") {
            ContentView(state: state)
                .onAppear {
                    appDelegate.onTerminate = {
                        Task { @MainActor in
                            state.shutdown()
                        }
                    }
                    NSApp.activate(ignoringOtherApps: true)
                }
        }
        .defaultSize(width: 1120, height: 700)
        .commands {
            CommandGroup(replacing: .newItem) {
                Button(state.strings.scanPage) {
                    state.openScanner()
                }
                .keyboardShortcut("n", modifiers: .command)
            }
            CommandMenu(state.strings.library) {
                Button(state.strings.resumeAll) { state.resumeAll() }
                    .keyboardShortcut("r", modifiers: [.command, .shift])
                Button(state.strings.pauseAll) { state.pauseAll() }
                    .keyboardShortcut("p", modifiers: [.command, .shift])
                Divider()
                Button(state.strings.clearCompleted) { state.clearCompleted() }
            }
        }

        Settings {
            SettingsView(state: state)
        }

        MenuBarExtra {
            MenuBarView(state: state)
        } label: {
            HStack(spacing: 4) {
                Image(systemName: state.snapshot.active_count > 0 ? "arrow.down.circle.fill" : "arrow.down.circle")
                if state.snapshot.active_count > 0 {
                    Text("\(state.snapshot.active_count)")
                        .font(.caption2.monospacedDigit())
                }
            }
        }
        .menuBarExtraStyle(.window)
    }
}
