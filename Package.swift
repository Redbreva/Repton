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
    dependencies: [
        .package(url: "https://github.com/Redbreva/BBCGameKit.git", from: "1.4.0"),
    ],
    targets: [
        .target(
            name: "ReptonCore",
            dependencies: [.product(name: "BBCFrame", package: "BBCGameKit")],
            path: "Sources/ReptonCore",
            linkerSettings: [.linkedFramework("CoreText"), .linkedFramework("CoreGraphics"), .linkedFramework("GameController"), .linkedLibrary("compression")]
        ),
        .target(
            name: "ReptonShell",
            dependencies: [
                "ReptonCore",
                .product(name: "BBCAppShell", package: "BBCGameKit"),
                .product(name: "BBCController", package: "BBCGameKit"),
                .product(name: "BBCFrame", package: "BBCGameKit"),
            ],
            path: "Sources/ReptonShell",
            linkerSettings: [.linkedFramework("AppKit"), .linkedFramework("AVFoundation"), .linkedFramework("QuartzCore")]
        ),
        .executableTarget(
            name: "ReptonApp",
            dependencies: ["ReptonCore", "ReptonShell"],
            path: "Sources/ReptonApp"
        ),
        .executableTarget(
            name: "ReptonTwoApp",
            dependencies: ["ReptonCore", "ReptonShell"],
            path: "Sources/ReptonTwoApp"
        ),
        .executableTarget(
            name: "ReptonTrace",
            dependencies: ["ReptonCore", "ReptonShell", .product(name: "BBCFrame", package: "BBCGameKit")],
            path: "Sources/ReptonTrace"
        ),
        .testTarget(
            name: "ReptonCoreTests",
            dependencies: ["ReptonCore", "ReptonShell"],
            path: "Tests/ReptonCoreTests"
        )
    ]
)
