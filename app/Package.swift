// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "NgoSen",
    // Provisional: the lowest supported macOS is not decided yet.
    platforms: [.macOS(.v13)],
    targets: [
        .executableTarget(name: "NgoSen", path: "Sources/NgoSen")
    ]
)
