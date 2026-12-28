cask "linkharbor" do
  version "1.1.0"
  sha256 "6a1cca8c1e8867ad9e22167736a6ac483c2c90c36beeba0a9c60d9ff38a18f5d"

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
