import SwiftUI
import WebKit

/// Visible, user-controlled WKWebView browser for JS-rendered download boxes or sites requiring direct user interaction.
/// Never solves or bypasses any verification check automatically; users interact directly in the visible page.
public struct InteractiveBrowserView: View {
    @ObservedObject var state: AppState
    let initialURL: String
    let onExtractedHTML: (String, String, String?) -> Void
    let onDirectDownload: (String, String?, String?) -> Void

    @Environment(\.dismiss) private var dismiss
    @StateObject private var browserModel = BrowserController()

    private var s: L10n { state.strings }

    public var body: some View {
        VStack(spacing: 0) {
            // Browser toolbar
            HStack(spacing: 8) {
                Button { browserModel.goBack() } label: {
                    Image(systemName: "chevron.backward")
                }
                .disabled(!browserModel.canGoBack)

                Button { browserModel.goForward() } label: {
                    Image(systemName: "chevron.forward")
                }
                .disabled(!browserModel.canGoForward)

                Button { browserModel.reload() } label: {
                    Image(systemName: browserModel.isLoading ? "xmark" : "arrow.clockwise")
                }

                TextField(s.quickURLPlaceholder, text: $browserModel.addressText)
                    .textFieldStyle(.roundedBorder)
                    .environment(\.layoutDirection, .leftToRight)
                    .onSubmit { browserModel.load(browserModel.addressText) }

                Button {
                    Task {
                        if let (url, html, cookies) = await browserModel.captureDOMWithCookies() {
                            onExtractedHTML(url, html, cookies)
                            dismiss()
                        }
                    }
                } label: {
                    Label(s.extractFromBrowser, systemImage: "arrow.down.doc.fill")
                        .fontWeight(.semibold)
                }
                .buttonStyle(.borderedProminent)
                .tint(state.accentTheme.primaryColor)

                Button(s.close) { dismiss() }
                    .keyboardShortcut(.escape, modifiers: [])
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)

            if browserModel.isLoading {
                ProgressView(value: max(0.08, browserModel.progress))
                    .progressViewStyle(.linear)
                    .tint(state.accentTheme.primaryColor)
            } else {
                Divider()
            }

            // Helpful banner
            HStack(spacing: 8) {
                Image(systemName: "info.circle.fill")
                    .foregroundStyle(state.accentTheme.primaryColor)
                Text(s.browserHint)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
                Spacer()
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 7)
            .background(state.accentTheme.primaryColor.opacity(0.08))

            Divider()

            WebViewContainer(controller: browserModel, onDirectDownload: { url, cookies, referer in
                onDirectDownload(url, cookies, referer)
            })
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .frame(minWidth: 940, idealWidth: 1060, minHeight: 650, idealHeight: 740)
        .tint(state.accentTheme.primaryColor)
        .preferredColorScheme(state.appearanceMode.colorScheme)
        .environment(\.locale, s.locale)
        .environment(\.layoutDirection, s.isRTL ? .rightToLeft : .leftToRight)
        .onAppear {
            browserModel.load(initialURL)
        }
    }
}

@MainActor
public final class BrowserController: NSObject, ObservableObject, WKNavigationDelegate, WKUIDelegate {
    @Published public var addressText: String = ""
    @Published public var canGoBack: Bool = false
    @Published public var canGoForward: Bool = false
    @Published public var isLoading: Bool = false
    @Published public var progress: Double = 0

    fileprivate weak var webView: WKWebView?
    fileprivate var onDirectDownload: ((String, String?, String?) -> Void)?
    private var observations: [NSKeyValueObservation] = []

    func attach(_ view: WKWebView) {
        self.webView = view
        view.navigationDelegate = self
        view.uiDelegate = self
        observations = [
            view.observe(\.estimatedProgress, options: .new) { [weak self] wv, _ in
                Task { @MainActor in self?.progress = wv.estimatedProgress }
            },
            view.observe(\.isLoading, options: .new) { [weak self] wv, _ in
                Task { @MainActor in self?.isLoading = wv.isLoading }
            },
            view.observe(\.canGoBack, options: .new) { [weak self] wv, _ in
                Task { @MainActor in self?.canGoBack = wv.canGoBack }
            },
            view.observe(\.canGoForward, options: .new) { [weak self] wv, _ in
                Task { @MainActor in self?.canGoForward = wv.canGoForward }
            },
            view.observe(\.url, options: .new) { [weak self] wv, _ in
                Task { @MainActor in
                    if let u = wv.url?.absoluteString, !u.isEmpty {
                        self?.addressText = u
                    }
                }
            }
        ]
    }

    public func load(_ raw: String) {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        let normalized = trimmed.hasPrefix("http://") || trimmed.hasPrefix("https://") ? trimmed : "https://\(trimmed)"
        addressText = normalized
        guard let url = URL(string: normalized) else { return }
        webView?.load(URLRequest(url: url))
    }

    public func goBack() { webView?.goBack() }
    public func goForward() { webView?.goForward() }
    public func reload() {
        if isLoading { webView?.stopLoading() }
        else { webView?.reload() }
    }

    public func cookieHeader(for urlString: String) async -> String? {
        guard let webView, let targetURL = URL(string: urlString), let host = targetURL.host?.lowercased() else {
            return nil
        }
        let all = await webView.configuration.websiteDataStore.httpCookieStore.allCookies()
        let matching = all.filter { cookie in
            let dom = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
            return host == dom || host.hasSuffix(".\(dom)")
        }
        guard !matching.isEmpty else { return nil }
        return matching.map { "\($0.name)=\($0.value)" }.joined(separator: "; ")
    }

    public func captureDOMWithCookies() async -> (String, String, String?)? {
        guard let webView else { return nil }
        let currentURL = webView.url?.absoluteString ?? addressText
        let cookies = await cookieHeader(for: currentURL)
        do {
            let result = try await webView.evaluateJavaScript("document.documentElement.outerHTML")
            if let html = result as? String, !html.isEmpty {
                return (currentURL, html, cookies)
            }
        } catch {
            return nil
        }
        return nil
    }

    public func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        if let url = navigationAction.request.url, navigationAction.navigationType == .linkActivated {
            let lowerPath = url.path.lowercased()
            let directExts = [".rar", ".zip", ".7z", ".dmg", ".pkg", ".iso", ".exe", ".msi", ".deb", ".rpm", ".apk", ".mp4", ".mkv", ".mov", ".mp3", ".flac", ".pdf", ".epub"]
            if directExts.contains(where: { lowerPath.hasSuffix($0) }) || lowerPath.range(of: #"\.\d{3}$"#, options: .regularExpression) != nil {
                let referer = webView.url?.absoluteString
                let targetStr = url.absoluteString
                Task { @MainActor in
                    let cookies = await self.cookieHeader(for: targetStr)
                    self.onDirectDownload?(targetStr, cookies, referer)
                }
                decisionHandler(.cancel)
                return
            }
        }
        decisionHandler(.allow)
    }

    public func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationResponse: WKNavigationResponse,
        decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void
    ) {
        if !navigationResponse.canShowMIMEType, let url = navigationResponse.response.url {
            let referer = webView.url?.absoluteString
            let targetStr = url.absoluteString
            Task { @MainActor in
                let cookies = await self.cookieHeader(for: targetStr)
                self.onDirectDownload?(targetStr, cookies, referer)
            }
            decisionHandler(.cancel)
            return
        }
        if let http = navigationResponse.response as? HTTPURLResponse,
           let disp = http.value(forHTTPHeaderField: "Content-Disposition")?.lowercased(),
           disp.contains("attachment"),
           let url = http.url {
            let referer = webView.url?.absoluteString
            let targetStr = url.absoluteString
            Task { @MainActor in
                let cookies = await self.cookieHeader(for: targetStr)
                self.onDirectDownload?(targetStr, cookies, referer)
            }
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.allow)
    }

    // Handle target="_blank" links cleanly inside the same browser tab
    public func webView(
        _ webView: WKWebView,
        createWebViewWith configuration: WKWebViewConfiguration,
        for navigationAction: WKNavigationAction,
        windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        if navigationAction.targetFrame == nil {
            webView.load(navigationAction.request)
        }
        return nil
    }
}

private struct WebViewContainer: NSViewRepresentable {
    let controller: BrowserController
    let onDirectDownload: (String, String?, String?) -> Void

    func makeNSView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()
        let wv = WKWebView(frame: .zero, configuration: config)
        wv.customUserAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.6 Safari/605.1.15"
        controller.onDirectDownload = onDirectDownload
        controller.attach(wv)
        return wv
    }

    func updateNSView(_ nsView: WKWebView, context: Context) {
        controller.onDirectDownload = onDirectDownload
    }
}
