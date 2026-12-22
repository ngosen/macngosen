// Draws the placeholder menu bar icon: tools/make-icon.swift <output.tiff>
import AppKit

let size = NSSize(width: 16, height: 16)
func draw(scale: Int) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 16 * scale, pixelsHigh: 16 * scale, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = size
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let text = NSAttributedString(
        string: "S", attributes: [.font: NSFont.boldSystemFont(ofSize: 13), .foregroundColor: NSColor.black])
    let box = text.size()
    text.draw(at: NSPoint(x: (size.width - box.width) / 2, y: (size.height - box.height) / 2))
    NSGraphicsContext.current = nil
    return rep
}
let image = NSImage(size: size)
image.addRepresentations([draw(scale: 1), draw(scale: 2)])
try image.tiffRepresentation!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
