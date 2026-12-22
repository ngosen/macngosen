// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "measure",
    platforms: [.macOS(.v13)],
    targets: [.executableTarget(name: "measure", swiftSettings: [.swiftLanguageMode(.v5)])]
)
