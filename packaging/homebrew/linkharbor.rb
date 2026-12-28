cask "linkharbor" do
  version "1.2.1"
  sha256 "1d2a85071186d7a443db6f8d432ba25de99509ddfecfd5cf3e189c8c81720b0a"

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
