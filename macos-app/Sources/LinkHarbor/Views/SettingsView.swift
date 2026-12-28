import SwiftUI

public struct SettingsView: View {
    @ObservedObject var state: AppState
    @State private var speedLimitKBText: String = "0"
    @State private var savedPasswordsText: String = ""
    @State private var proxyText: String = ""

    private var s: L10n { state.strings }

    public var body: some View {
        TabView {
            generalTab
                .tabItem { Label(s.tabGeneral, systemImage: "gearshape") }

            appearanceTab
                .tabItem { Label(s.tabAppearance, systemImage: "paintpalette") }

            engineTab
                .tabItem { Label(s.tabDownloads, systemImage: "bolt.horizontal") }

            aiTab
                .tabItem { Label(s.tabAI, systemImage: "sparkles") }

            proTab
                .tabItem { Label(s.tabPro, systemImage: "heart") }
        }
        .padding(18)
        .frame(width: 620, height: 530)
        .tint(state.accentTheme.primaryColor)
        .preferredColorScheme(state.appearanceMode.colorScheme)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
        .onAppear {
            speedLimitKBText = "\(state.snapshot.config.speed_limit_bps / 1024)"
            savedPasswordsText = (state.snapshot.config.saved_passwords ?? []).joined(separator: "\n")
            proxyText = state.snapshot.config.proxy_url ?? ""
        }
    }

    private var generalTab: some View {
        Form {
            Section {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(s.defaultFolder)
                        Text(state.bookmarkManager.folderURL.path)
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                            .truncationMode(.middle)
                            .environment(\.layoutDirection, .leftToRight)
                    }
                    Spacer()
                    Button(s.chooseFolder) {
                        state.chooseDefaultFolder()
                    }
                }

                Toggle(s.autoCategorize, isOn: Binding(
                    get: { state.snapshot.config.auto_categorize_folders },
                    set: { val in state.updateConfig { $0.auto_categorize_folders = val } }
                ))
                Toggle(s.startImmediately, isOn: Binding(
                    get: { state.snapshot.config.start_immediately },
                    set: { val in state.updateConfig { $0.start_immediately = val } }
                ))
                Toggle(s.clipboardMonitor, isOn: $state.clipboardMonitorEnabled)
                Toggle(s.notificationsEnabled, isOn: $state.notificationsEnabled)
            }

            Section(s.schedulerSection) {
                Toggle(s.scheduleEnabled, isOn: $state.scheduleEnabled)
                if state.scheduleEnabled {
                    HStack {
                        Stepper("\(s.startTimeLabel): \(String(format: "%02d:00", state.scheduleStartHour))", value: $state.scheduleStartHour, in: 0...23)
                        Stepper("\(s.stopTimeLabel): \(String(format: "%02d:00", state.scheduleStopHour))", value: $state.scheduleStopHour, in: 0...23)
                    }
                    .font(.caption)
                }
                Picker(s.postQueueLabel, selection: $state.postQueueAction) {
                    Text(s.postNone).tag(PostQueueAction.none)
                    Text(s.postQuit).tag(PostQueueAction.quitApp)
                }
            }

            Section(s.exportHistory) {
                HStack(spacing: 10) {
                    Button(s.exportJSON) { state.exportHistory(format: "json") }
                    Button(s.exportCSV) { state.exportHistory(format: "csv") }
                    if !state.storeManager.isPro {
                        Text(s.proBadge)
                            .font(.system(size: 9, weight: .bold))
                            .foregroundStyle(.white)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(state.accentTheme.diagonalGradient, in: Capsule())
                    }
                }
                Text(s.privacyNote)
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }

    private var appearanceTab: some View {
        Form {
            Section {
                Picker(s.language, selection: $state.language) {
                    ForEach(AppLanguage.allCases) { lang in
                        Text(lang.displayName).tag(lang)
                    }
                }

                Picker(s.appearanceMode, selection: $state.appearanceMode) {
                    ForEach(AppearanceMode.allCases) { mode in
                        Text(s.appearanceName(mode)).tag(mode)
                    }
                }
                .pickerStyle(.segmented)

                Toggle(s.compactRows, isOn: $state.compactRows)
            }

            Section(s.accentTheme) {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 95), spacing: 10)], spacing: 10) {
                    ForEach(AccentTheme.allCases) { theme in
                        let selected = state.accentTheme == theme
                        Button {
                            state.accentTheme = theme
                        } label: {
                            VStack(spacing: 6) {
                                Circle()
                                    .fill(theme.diagonalGradient)
                                    .frame(width: 28, height: 28)
                                    .overlay(
                                        Image(systemName: "checkmark")
                                            .font(.caption.weight(.bold))
                                            .foregroundStyle(.white)
                                            .opacity(selected ? 1 : 0)
                                    )
                                Text(s.accentName(theme))
                                    .font(.caption2.weight(selected ? .semibold : .regular))
                                    .lineLimit(1)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 8)
                            .background(
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .fill(selected ? theme.primaryColor.opacity(0.14) : Color.primary.opacity(0.04))
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .strokeBorder(selected ? theme.primaryColor : Color.clear, lineWidth: 1.5)
                            )
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.vertical, 4)
            }
        }
        .formStyle(.grouped)
    }

    private var engineTab: some View {
        Form {
            Section {
                Stepper(
                    "\(s.maxConcurrent): \(state.snapshot.config.max_concurrent_downloads)",
                    value: Binding(
                        get: { state.snapshot.config.max_concurrent_downloads },
                        set: { val in
                            if val > state.storeManager.maxAllowedConcurrent {
                                state.showPaywallSheet = true
                            } else {
                                state.updateConfig { $0.max_concurrent_downloads = val }
                            }
                        }
                    ),
                    in: 1...10
                )

                Stepper(
                    "\(s.segmentsPerFile): \(state.snapshot.config.segments_per_download)",
                    value: Binding(
                        get: { state.snapshot.config.segments_per_download },
                        set: { val in
                            if val > state.storeManager.maxAllowedSegments {
                                state.showPaywallSheet = true
                            } else {
                                state.updateConfig { $0.segments_per_download = val }
                            }
                        }
                    ),
                    in: 1...16
                )

                Stepper(
                    "\(s.maxRetries): \(state.snapshot.config.max_retries)",
                    value: Binding(
                        get: { Int(state.snapshot.config.max_retries) },
                        set: { val in state.updateConfig { $0.max_retries = UInt32(val) } }
                    ),
                    in: 0...10
                )

                HStack {
                    Text(s.speedLimit)
                    Spacer()
                    TextField(s.speedLimitKB, text: $speedLimitKBText)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 90)
                        .disabled(!state.storeManager.isPro)
                        .onSubmit { applySpeedLimit() }
                    Button(s.save) {
                        if state.storeManager.isPro { applySpeedLimit() }
                        else { state.showPaywallSheet = true }
                    }
                    .controlSize(.small)
                }

                HStack {
                    Text(s.proxyLabel)
                    Spacer()
                    TextField(s.proxyPlaceholder, text: $proxyText)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: 210)
                        .environment(\.layoutDirection, .leftToRight)
                    Button(s.save) {
                        let p = proxyText.trimmingCharacters(in: .whitespacesAndNewlines)
                        state.updateConfig { $0.proxy_url = p.isEmpty ? nil : p }
                        state.showToast(s.save)
                    }
                    .controlSize(.small)
                }

                Toggle(s.autoChecksum, isOn: Binding(
                    get: { state.snapshot.config.verify_checksum_on_complete },
                    set: { val in state.updateConfig { $0.verify_checksum_on_complete = val } }
                ))

                Label(s.engineBoostNote, systemImage: "cpu.fill")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }

            Section(s.archiveSection) {
                Toggle(s.autoExtractToggle, isOn: Binding(
                    get: { state.snapshot.config.auto_extract_archives ?? false },
                    set: { val in state.updateConfig { $0.auto_extract_archives = val } }
                ))
                Toggle(s.deleteArchiveAfterToggle, isOn: Binding(
                    get: { state.snapshot.config.delete_archive_after_extract ?? false },
                    set: { val in state.updateConfig { $0.delete_archive_after_extract = val } }
                ))
                VStack(alignment: .leading, spacing: 4) {
                    Text(s.savedPasswordsTitle)
                        .font(.caption)
                    TextEditor(text: $savedPasswordsText)
                        .font(.system(size: 11.5, design: .monospaced))
                        .frame(height: 62)
                        .environment(\.layoutDirection, .leftToRight)
                        .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(Color.primary.opacity(0.14)))
                    HStack {
                        Text(s.archiveEngineNote)
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                        Spacer()
                        Button(s.save) {
                            let list = savedPasswordsText
                                .components(separatedBy: .newlines)
                                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                                .filter { !$0.isEmpty }
                            state.updateConfig { $0.saved_passwords = list }
                        }
                        .controlSize(.small)
                    }
                }
            }

            if !state.storeManager.isPro {
                Section {
                    HStack {
                        Text(s.proLimitBanner)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        Spacer()
                        Button(s.upgradeToPro) { state.showPaywallSheet = true }
                            .controlSize(.small)
                    }
                }
            }
        }
        .formStyle(.grouped)
    }

    private var mcpBinaryPath: String {
        if let res = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/linkharbor-mcp") as URL?,
           FileManager.default.fileExists(atPath: res.path) {
            return res.path
        }
        return "/Applications/LinkHarbor.app/Contents/Helpers/linkharbor-mcp"
    }

    private var aiTab: some View {
        let bin = mcpBinaryPath
        let jsonConfig = """
        {
          "mcpServers": {
            "linkharbor": {
              "command": "\(bin)",
              "args": []
            }
          }
        }
        """
        let claudeCmd = "claude mcp add linkharbor -- \"\(bin)\""
        let codexToml = """
        [mcp_servers.linkharbor]
        command = "\(bin)"
        args = []
        """

        return Form {
            Section {
                VStack(alignment: .leading, spacing: 4) {
                    Text(s.aiTitle)
                        .font(.headline)
                    Text(s.aiSubtitle)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }

                Toggle(s.aiBridgeToggle, isOn: Binding(
                    get: { state.snapshot.config.ai_bridge_enabled ?? true },
                    set: { val in
                        state.updateConfig { $0.ai_bridge_enabled = val }
                        state.showToast(s.aiRestartNote)
                    }
                ))

                HStack {
                    Image(systemName: "checkmark.circle.fill")
                        .foregroundStyle((state.snapshot.config.ai_bridge_enabled ?? true) ? .green : .secondary)
                    Text("127.0.0.1:\(state.snapshot.config.ai_bridge_port ?? 47621)  •  \(bin)")
                        .font(.caption2.monospaced())
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .environment(\.layoutDirection, .leftToRight)
                }
            }

            Section(s.openWizardBtn) {
                Button {
                    state.showAIOnboardingSheet = true
                } label: {
                    Label(s.openWizardBtn, systemImage: "wand.and.stars")
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)
                .controlSize(.small)
            }

            Section("One-Click Setup") {
                HStack(spacing: 8) {
                    Button("Copy Antigravity / Claude JSON") {
                        state.copyToClipboard(jsonConfig, feedback: s.copiedToast)
                    }
                    Button("Copy Claude Code CLI") {
                        state.copyToClipboard(claudeCmd, feedback: s.copiedToast)
                    }
                    Button("Copy Codex TOML") {
                        state.copyToClipboard(codexToml, feedback: s.copiedToast)
                    }
                }
                .controlSize(.small)

                Text("Tools: download_and_wait • smart_scan_and_download • scan_page • probe_links • enqueue_downloads • list_downloads • control_download • extract_archive • verify_sha256")
                    .font(.system(size: 10, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .environment(\.layoutDirection, .leftToRight)

                Text(s.aiSecurityNote)
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
            }
        }
        .formStyle(.grouped)
    }

    private var proTab: some View {
        VStack(spacing: 14) {
            ZStack {
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(state.accentTheme.diagonalGradient)
                    .frame(width: 56, height: 56)
                Image(systemName: "heart.fill")
                    .font(.system(size: 24, weight: .bold))
                    .foregroundStyle(.white)
            }

            Text(s.supportTitle)
                .font(.title3.weight(.semibold))

            Text(s.supportSubtitle)
                .font(.callout)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 420)

            Button(s.openSupportSheet) {
                state.showPaywallSheet = true
            }
            .buttonStyle(.borderedProminent)
            .tint(state.accentTheme.primaryColor)

            HStack(spacing: 10) {
                Button(s.checkUpdates) {
                    Task { await state.updateChecker.check(silent: false) }
                }
                .buttonStyle(.bordered)
                .controlSize(.small)

                if state.updateChecker.isChecking {
                    ProgressView().controlSize(.small)
                } else if let note = state.updateChecker.statusNote {
                    Text(note == "v\(UpdateChecker.currentVersion)" ? "\(s.upToDate) (\(note))" : note)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                }
            }

            Text(s.browserExtNote)
                .font(.caption2)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 440)
                .padding(.top, 2)

            Text(s.openSourceCredits)
                .font(.caption2)
                .foregroundStyle(.tertiary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 420)
                .padding(.top, 4)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func applySpeedLimit() {
        let kb = UInt64(speedLimitKBText.trimmingCharacters(in: .whitespaces)) ?? 0
        state.updateConfig { $0.speed_limit_bps = kb * 1024 }
    }
}
