import AppKit
import SwiftUI
import UserNotifications

final class AppDelegate: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
    var onTerminate: (() -> Void)?
    var onOpenURL: ((URL) -> Void)?
    var onNotificationAction: ((String, String) -> Void)?

    func applicationDidFinishLaunching(_ notification: Notification) {
        if Bundle.main.bundleIdentifier != nil {
            UNUserNotificationCenter.current().delegate = self
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        onTerminate?()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        for url in urls {
            onOpenURL?(url)
        }
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        if let id = response.notification.request.content.userInfo["download_id"] as? String {
            let action = response.actionIdentifier
            Task { @MainActor in
                self.onNotificationAction?(action, id)
            }
        }
        completionHandler()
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
                        Task { @MainActor in state.shutdown() }
                    }
                    appDelegate.onOpenURL = { url in
                        Task { @MainActor in state.handleIncomingURLScheme(url) }
                    }
                    appDelegate.onNotificationAction = { action, id in
                        Task { @MainActor in state.handleNotificationAction(actionID: action, downloadID: id) }
                    }
                    state.applyWindowLayoutDirection()
                    NSApp.activate(ignoringOtherApps: true)
                }
                .onOpenURL { url in
                    state.handleIncomingURLScheme(url)
                }
                .onChange(of: state.language) { _, _ in
                    state.applyWindowLayoutDirection()
                }
        }
        .defaultSize(width: 1180, height: 740)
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
                Button(state.strings.quickLook) {
                    if let sel = state.selectedItem { state.previewWithQuickLook(sel) }
                }
                .keyboardShortcut(.space, modifiers: [])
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
