import AppKit
import CoreGraphics
import Foundation

guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: swift generate_icon.swift <output-icns-path>\n", stderr)
    exit(1)
}

let outputICNS = URL(fileURLWithPath: CommandLine.arguments[1])
let tempIconset = URL(fileURLWithPath: "/tmp/LinkHarbor-\(UUID().uuidString).iconset", isDirectory: true)
try FileManager.default.createDirectory(at: tempIconset, withIntermediateDirectories: true)

func renderIcon(size: Int) -> Data {
    let s = CGFloat(size)
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: size,
        pixelsHigh: size,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )!
    rep.size = NSSize(width: s, height: s)
    NSGraphicsContext.saveGraphicsState()
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = ctx
    let cg = ctx.cgContext

    cg.clear(CGRect(x: 0, y: 0, width: s, height: s))

    // macOS HIG squircle canvas padding (~9.7% inset on 1024px)
    let pad = s * 0.095
    let bodyRect = CGRect(x: pad, y: pad, width: s - pad * 2, height: s - pad * 2)
    let radius = bodyRect.width * 0.223
    let squircle = CGPath(roundedRect: bodyRect, cornerWidth: radius, cornerHeight: radius, transform: nil)

    // Subtle drop shadow
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -s * 0.018), blur: s * 0.04, color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.30))
    cg.addPath(squircle)
    cg.setFillColor(CGColor(red: 0.04, green: 0.34, blue: 0.44, alpha: 1))
    cg.fillPath()
    cg.restoreGState()

    // Gradient background: Deep Ocean -> Persian Teal -> Crisp Aqua highlight
    cg.saveGState()
    cg.addPath(squircle)
    cg.clip()

    let colorSpace = CGColorSpaceCreateDeviceRGB()
    let colors = [
        CGColor(red: 0.03, green: 0.19, blue: 0.36, alpha: 1.0),
        CGColor(red: 0.04, green: 0.46, blue: 0.56, alpha: 1.0),
        CGColor(red: 0.13, green: 0.72, blue: 0.70, alpha: 1.0)
    ] as CFArray
    let grad = CGGradient(colorsSpace: colorSpace, colors: colors, locations: [0.0, 0.55, 1.0])!
    cg.drawLinearGradient(
        grad,
        start: CGPoint(x: bodyRect.minX, y: bodyRect.minY),
        end: CGPoint(x: bodyRect.maxX, y: bodyRect.maxY),
        options: []
    )

    // Soft radial sheen top-left
    let sheenColors = [
        CGColor(red: 1, green: 1, blue: 1, alpha: 0.28),
        CGColor(red: 1, green: 1, blue: 1, alpha: 0.0)
    ] as CFArray
    let sheen = CGGradient(colorsSpace: colorSpace, colors: sheenColors, locations: [0.0, 1.0])!
    cg.drawRadialGradient(
        sheen,
        startCenter: CGPoint(x: bodyRect.minX + bodyRect.width * 0.28, y: bodyRect.maxY - bodyRect.height * 0.18),
        startRadius: 0,
        endCenter: CGPoint(x: bodyRect.minX + bodyRect.width * 0.28, y: bodyRect.maxY - bodyRect.height * 0.18),
        endRadius: bodyRect.width * 0.65,
        options: []
    )

    // Crisp inner hairline highlight
    cg.addPath(squircle)
    cg.setStrokeColor(CGColor(red: 1, green: 1, blue: 1, alpha: 0.22))
    cg.setLineWidth(max(1, s * 0.01))
    cg.strokePath()

    // Crisp white harbor basin arc + solid unified download arrow (no alpha overlap)
    let cx = s * 0.5
    let trayY = bodyRect.minY + bodyRect.height * 0.25
    let trayHalfW = bodyRect.width * 0.27
    let strokeW = max(2, s * 0.068)

    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -s * 0.015), blur: s * 0.032, color: CGColor(red: 0, green: 0.14, blue: 0.22, alpha: 0.34))

    // Draw harbor tray using transparency layer so strokes compose cleanly at full opacity
    cg.beginTransparencyLayer(auxiliaryInfo: nil)
    cg.setStrokeColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1.0))
    cg.setLineWidth(strokeW)
    cg.setLineCap(.round)
    cg.setLineJoin(.round)

    // Sleek harbor dock U-arc
    cg.beginPath()
    cg.move(to: CGPoint(x: cx - trayHalfW, y: trayY + bodyRect.height * 0.11))
    cg.addLine(to: CGPoint(x: cx - trayHalfW, y: trayY + bodyRect.height * 0.03))
    cg.addQuadCurve(
        to: CGPoint(x: cx, y: trayY - bodyRect.height * 0.03),
        control: CGPoint(x: cx - trayHalfW, y: trayY - bodyRect.height * 0.03)
    )
    cg.addQuadCurve(
        to: CGPoint(x: cx + trayHalfW, y: trayY + bodyRect.height * 0.03),
        control: CGPoint(x: cx + trayHalfW, y: trayY - bodyRect.height * 0.03)
    )
    cg.addLine(to: CGPoint(x: cx + trayHalfW, y: trayY + bodyRect.height * 0.11))
    cg.strokePath()

    // Central downward arrow
    let arrowTop = bodyRect.maxY - bodyRect.height * 0.21
    let arrowTip = trayY + bodyRect.height * 0.16
    let headW = bodyRect.width * 0.175
    let headH = bodyRect.height * 0.16

    cg.beginPath()
    cg.move(to: CGPoint(x: cx, y: arrowTop))
    cg.addLine(to: CGPoint(x: cx, y: arrowTip))
    cg.strokePath()

    cg.beginPath()
    cg.move(to: CGPoint(x: cx - headW, y: arrowTip + headH))
    cg.addLine(to: CGPoint(x: cx, y: arrowTip))
    cg.addLine(to: CGPoint(x: cx + headW, y: arrowTip + headH))
    cg.strokePath()
    cg.endTransparencyLayer()
    cg.restoreGState()

    // Subtle frosted parallel stream capsule bars at top-left & top-right (multi-segment motif)
    let barW = strokeW * 0.56
    let barX = bodyRect.width * 0.175
    cg.setFillColor(CGColor(red: 0.78, green: 0.99, blue: 0.97, alpha: 0.62))
    let leftTopBar = CGRect(x: cx - barX - barW * 0.5, y: arrowTop - bodyRect.height * 0.15, width: barW, height: bodyRect.height * 0.13)
    let rightTopBar = CGRect(x: cx + barX - barW * 0.5, y: arrowTop - bodyRect.height * 0.11, width: barW, height: bodyRect.height * 0.09)
    cg.addPath(CGPath(roundedRect: leftTopBar, cornerWidth: barW * 0.5, cornerHeight: barW * 0.5, transform: nil))
    cg.addPath(CGPath(roundedRect: rightTopBar, cornerWidth: barW * 0.5, cornerHeight: barW * 0.5, transform: nil))
    cg.fillPath()

    cg.restoreGState()
    NSGraphicsContext.restoreGraphicsState()

    return rep.representation(using: .png, properties: [:])!
}

let sizes: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]

for (name, px) in sizes {
    let data = renderIcon(size: px)
    try data.write(to: tempIconset.appendingPathComponent(name))
}

try FileManager.default.createDirectory(at: outputICNS.deletingLastPathComponent(), withIntermediateDirectories: true)

let proc = Process()
proc.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
proc.arguments = ["-c", "icns", tempIconset.path, "-o", outputICNS.path]
try proc.run()
proc.waitUntilExit()
guard proc.terminationStatus == 0 else {
    fputs("iconutil failed with status \(proc.terminationStatus)\n", stderr)
    exit(1)
}
try? FileManager.default.removeItem(at: tempIconset)
print("Generated \(outputICNS.path)")
