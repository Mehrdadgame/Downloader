cask "linkharbor" do
  version "1.2.2"
  sha256 "82a0ca5bdedd81b16cf1f0fb7371b8a9d48d3f7253f3c472fea0f73c81d41c62"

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
