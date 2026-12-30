// swift-tools-version: 5.9
import PackageDescription
import Foundation

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let framework = "Frameworks/cactus-macos.xcframework"
let hasCactus = FileManager.default.fileExists(atPath: root.appendingPathComponent(framework).path)
let cactusTargets: [Target] = hasCactus ? [.binaryTarget(name: "cactus", path: framework)] : []
let cactusDependencies: [Target.Dependency] = hasCactus ? [.target(name: "cactus")] : []

let package = Package(
    name: "NeedleDiveMac",
    platforms: [.macOS(.v13)],
    products: [.executable(name: "NeedleDiveMac", targets: ["NeedleDiveMac"])],
    targets: cactusTargets + [
        .executableTarget(
            name: "NeedleDiveMac",
            dependencies: cactusDependencies,
            resources: [.copy("Resources/logo.png")],
            linkerSettings: [.unsafeFlags([
                "-Xlinker", "-sectcreate", "-Xlinker", "__TEXT", "-Xlinker", "__info_plist",
                "-Xlinker", root.appendingPathComponent("Support/Info.plist").path
            ])]
        )
    ]
)
