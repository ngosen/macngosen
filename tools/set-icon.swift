// Gives a file or a mounted volume an icon in the Finder: tools/set-icon.swift <icon.icns> <path>
import AppKit

let arguments = CommandLine.arguments
guard arguments.count == 3, let icon = NSImage(contentsOfFile: arguments[1]), NSWorkspace.shared.setIcon(icon, forFile: arguments[2]) else {
    FileHandle.standardError.write("set-icon: the icon was not set\n".data(using: .utf8)!)
    exit(1)
}
