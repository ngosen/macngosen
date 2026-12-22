// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "NgoSen",
    // Provisional: the lowest version the release supports is not decided yet.
    platforms: [.macOS(.v13)],
    targets: [
        .target(name: "CField", path: "Sources/CField"),
        .executableTarget(
            name: "NgoSen",
            dependencies: ["CField"],
            path: "Sources/NgoSen",
            // tools/build.sh passes the directory cargo built the library in.
            linkerSettings: [.linkedLibrary("macngosen_field")]
        ),
    ]
)
