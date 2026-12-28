cask "linkharbor" do
  version "1.2.0"
  sha256 "a0f33cb321f18df91946d3822b00331cd605e046a0f23ba6b8573147261ca3ed"

  url "https://github.com/Mehrdadgame/Downloader/releases/download/v#{version}/LinkHarbor-v#{version}-arm64.dmg"
  name "LinkHarbor"
  desc "Fast native macOS download manager built with SwiftUI and Rust"
  homepage "https://github.com/Mehrdadgame/Downloader"

  depends_on arch: :arm64
  depends_on macos: ">= :sonoma"

  app "LinkHarbor.app"

  zap trash: [
    "~/Library/Application Support/LinkHarbor",
    "~/Library/Preferences/com.linkharbor.app.plist",
    "~/Library/Containers/com.linkharbor.app",
  ]
end
