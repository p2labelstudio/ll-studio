// swift-tools-version:5.9
// LL Studio for iPhone. `LLCore` wraps the Rust engine (liblabelcore.a, built by
// scripts/build-core.sh); `LLStudio` is the SwiftUI app (built with Xcode or xtool, see
// README.md). On Linux only LLCore and its tests build (scripts/test-linux.sh).
import PackageDescription

let core = Context.environment["LABELCORE_DIR"] ?? "build/core"

var products: [Product] = [.library(name: "LLCore", targets: ["LLCore"])]
var targets: [Target] = [
    .target(name: "CLabelCore", path: "Sources/CLabelCore", linkerSettings: [.unsafeFlags(["-L\(core)"])]),
    .target(name: "LLCore", dependencies: ["CLabelCore"], path: "Sources/LLCore"),
    .testTarget(
        name: "LLCoreTests", dependencies: ["LLCore"], path: "Tests/LLCoreTests",
        linkerSettings: [.linkedLibrary("m"), .linkedLibrary("dl"), .linkedLibrary("pthread")]
    ),
]
#if os(macOS) || os(iOS)
products.append(.executable(name: "LLStudio", targets: ["LLStudio"]))
targets.append(.executableTarget(name: "LLStudio", dependencies: ["LLCore"], path: "Sources/LLStudio"))
#endif

let package = Package(
    name: "LLStudio",
    platforms: [.iOS(.v16), .macOS(.v13)],
    products: products,
    targets: targets
)
