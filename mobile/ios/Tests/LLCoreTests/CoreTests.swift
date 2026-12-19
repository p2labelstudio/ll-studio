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


    func testEditSaveReopenAndSyncSignedOut() throws {
        try Core.engine("create", ["width":50, "height":30, "name":"Synthetic edit"])
        let idx = try XCTUnwrap(Core.engine("add", ["kind":"text"]) as? Int)
        let id = try XCTUnwrap(Core.engine("save") as? String)
        try Core.cloud("set_server", ["server":"http://127.0.0.1:9"])
        for content in ["A-001", "Updated 00042"] {
            XCTAssertEqual(try Core.engine("update", ["index":idx, "patch":["content":content]]) as? Bool, true)
            let before = try Core.render(page:0,dpi:203)
            XCTAssertEqual(try Core.engine("save") as? String, id)
            try Core.engine("create", ["width":40,"height":20,"name":"Unrelated"])
            let reopened = try XCTUnwrap(Core.engine("open", ["id":id]) as? [String:Any])
            let elements = try XCTUnwrap(reopened["elements"] as? [[String:Any]])
            XCTAssertEqual(elements[idx]["content"] as? String, content)
            let after = try Core.render(page:0,dpi:203)
            XCTAssertEqual(before.rgba == after.rgba,true)
            let results = try XCTUnwrap(Core.engine("list", ["query":"Synthetic edit"]) as? [[String:Any]])
            XCTAssertEqual(results.count,1)
            for method in ["sync_label","receive_changes"] {
                let response = try XCTUnwrap(Core.cloud(method, ["id":id]) as? [String:Any])
                XCTAssertEqual(response["sent"] as? Int,0)
                XCTAssertEqual(response["received"] as? Int,0)
            }
        }
        XCTAssertEqual(try Core.engine("update", ["index":9999,"patch":["content":"invalid"]]) as? Bool,false)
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
