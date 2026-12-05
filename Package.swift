// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "Repton",
    platforms: [
        .macOS(.v14)
    ],
    products: [
        .library(name: "ReptonCore", targets: ["ReptonCore"]),
        .executable(name: "ReptonApp", targets: ["ReptonApp"]),
        .executable(name: "ReptonTwoApp", targets: ["ReptonTwoApp"]),
        .executable(name: "repton-trace", targets: ["ReptonTrace"])
    ],
    targets: [
        .target(
            name: "ReptonCore",
            path: "Sources/ReptonCore",
            linkerSettings: [.linkedFramework("CoreText"), .linkedFramework("CoreGraphics"), .linkedFramework("GameController"), .linkedLibrary("compression")]
        ),
        .executableTarget(
            name: "ReptonApp",
            dependencies: ["ReptonCore"],
            path: "Sources/ReptonApp",
            linkerSettings: [.linkedFramework("AppKit"), .linkedFramework("AVFoundation"), .linkedFramework("GameController")]
        ),
        .executableTarget(
            name: "ReptonTwoApp",
            dependencies: ["ReptonCore"],
            path: "Sources/ReptonTwoApp",
            linkerSettings: [.linkedFramework("AppKit"), .linkedFramework("AVFoundation"), .linkedFramework("GameController")]
        ),
        .executableTarget(
            name: "ReptonTrace",
            dependencies: ["ReptonCore"],
            path: "Sources/ReptonTrace"
        ),
        .testTarget(
            name: "ReptonCoreTests",
            dependencies: ["ReptonCore"],
            path: "Tests/ReptonCoreTests"
        )
    ]
)
