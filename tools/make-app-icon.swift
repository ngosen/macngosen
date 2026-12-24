// Makes the application icon from the square logo: tools/make-app-icon.swift <logo.png> <out.iconset>
// The logo is cut to the rounded square macOS icons sit in, with the margin the system grid leaves.
import AppKit

let arguments = CommandLine.arguments
guard arguments.count == 3, let logo = NSImage(contentsOfFile: arguments[1]) else {
    FileHandle.standardError.write("usage: make-app-icon.swift <logo.png> <out.iconset>\n".data(using: .utf8)!)
    exit(2)
}
try FileManager.default.createDirectory(atPath: arguments[2], withIntermediateDirectories: true)

func draw(pixels: Int) -> Data {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSGraphicsContext.current?.imageInterpolation = .high
    // The system grid: an 824 point square in a 1024 point canvas, corners of 185.4.
    let scale = CGFloat(pixels) / 1024
    let box = NSRect(x: 100 * scale, y: 100 * scale, width: 824 * scale, height: 824 * scale)
    NSBezierPath(roundedRect: box, xRadius: 185.4 * scale, yRadius: 185.4 * scale).addClip()
    logo.draw(in: box)
    NSGraphicsContext.current?.flushGraphics()
    return rep.representation(using: .png, properties: [:])!
}

for (points, scale) in [(16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2), (512, 1), (512, 2)] {
    let name = "icon_\(points)x\(points)\(scale == 2 ? "@2x" : "").png"
    try draw(pixels: points * scale).write(to: URL(fileURLWithPath: arguments[2]).appendingPathComponent(name))
}
