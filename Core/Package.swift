// swift-tools-version: 6.3
import PackageDescription

let package = Package(
    name: "Core",
    platforms: [.macOS(.v14)],
    products: [
        .library(name: "Core", targets: ["Core"])
    ],
    dependencies: [
        .package(url: "https://github.com/jpsim/Yams.git", from: "6.3.0")
    ],
    targets: [
        .target(name: "Core", dependencies: [.product(name: "Yams", package: "Yams")]),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
    ]
)
