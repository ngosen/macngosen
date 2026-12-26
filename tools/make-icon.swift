// Draws the menu bar icon: tools/make-icon.swift <output.tiff>
// The two lotus shoots of the logo in one color, the drawing Ngó Sen on Linux has in its tray
// (fcitx-ngosen-default-black.svg). Only the shape counts: macOS colors a template image.
import AppKit

let size = NSSize(width: 16, height: 16)

/// One shoot along the x axis, from the foot of the V to its tip. `side` mirrors it.
func shoot(_ side: CGFloat) -> NSBezierPath {
    func p(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: x, y: y * side) }
    let path = NSBezierPath()
    path.move(to: p(0, -1.55))
    path.curve(to: p(5.65, -2.5), controlPoint1: p(1.81, -2.5), controlPoint2: p(3.62, -2.5))
    path.line(to: p(18.09, -2.6))
    path.curve(to: p(22.62, -1), controlPoint1: p(20.81, -2.6), controlPoint2: p(22.39, -1.45))
    path.curve(to: p(18.09, 2.1), controlPoint1: p(22.39, -0.55), controlPoint2: p(20.81, 1.4))
    path.line(to: p(5.65, 2.5))
    path.curve(to: p(0, 1.55), controlPoint1: p(3.62, 2.5), controlPoint2: p(1.81, 2.5))
    path.close()
    path.append(NSBezierPath(ovalIn: NSRect(x: -1.55, y: -1.55, width: 3.1, height: 3.1)))
    path.windingRule = .nonZero
    return path
}

func draw(scale: Int) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 16 * scale, pixelsHigh: 16 * scale, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = size
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSColor.black.setFill()
    for (angle, side) in [(CGFloat(111.8), CGFloat(-1)), (68.2, 1)] {
        let path = shoot(side)
        var place = AffineTransform(translationByX: 8, byY: 2.1)
        // The drawing is some 23 units high; a menu bar symbol is some 13 points.
        place.scale(0.575)
        place.rotate(byDegrees: angle)
        path.transform(using: place)
        path.fill()
    }
    NSGraphicsContext.current = nil
    return rep
}
let image = NSImage(size: size)
image.addRepresentations([draw(scale: 1), draw(scale: 2), draw(scale: 3)])
try image.tiffRepresentation!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
