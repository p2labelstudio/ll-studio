// The Swift wrapper over the real engine: runs on macOS and on Linux (Docker swift image)
// against the core built for the host (see scripts/test-linux.sh).
import Foundation
import XCTest
@testable import LLCore

final class CoreTests: XCTestCase {
    static let started: Void = {
        let base = FileManager.default.temporaryDirectory.appendingPathComponent("llcore-\(ProcessInfo.processInfo.processIdentifier)")
        try! Core.start(files: base.appendingPathComponent("files"), cache: base.appendingPathComponent("cache"))
    }()

    override func setUp() {
        _ = CoreTests.started
    }

    func testMakeRenderAndEncodeALabel() throws {
        let made = try Core.engine("create", ["width": 50, "height": 30, "name": "Shelf"]) as? [String: Any]
        XCTAssertNotNil(made)
        let page = try Core.render(page: 0, dpi: 203)
        XCTAssertEqual(page.rgba.count, page.width * page.height * 4)
        XCTAssertGreaterThan(page.width, 300)
        let job = try Core.printJob(["pages": [0], "copies": 1, "dpi": 203, "language": "tspl"])
        XCTAssertTrue(String(decoding: job.prefix(200), as: UTF8.self).contains("SIZE"))
        let saved = try Core.engine("save") as? String
        XCTAssertFalse((saved ?? "").isEmpty)
        let list = try Core.engine("list", ["query": "shelf"]) as? [[String: Any]]
        XCTAssertEqual(list?.count, 1)
    }

    func testErrorsComeBackAsMessages() {
        XCTAssertThrowsError(try Core.engine("no_such_call")) { error in
            XCTAssertTrue((error as? CoreError)?.errorDescription?.contains("no_such_call") ?? false)
        }
    }

    /// Account calls go through Swift's network: an unreachable server is a readable error.
    func testAccountCallsUseTheNetwork() throws {
        _ = try Core.cloud("set_server", ["server": "http://127.0.0.1:9"])
        XCTAssertThrowsError(try Core.cloud("sign_in", ["email": "a@b.c", "password": "x", "device": "test"]))
        let status = try Core.cloud("status") as? [String: Any]
        XCTAssertEqual(status?["server"] as? String, "http://127.0.0.1:9")
    }
}
