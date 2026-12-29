import Foundation
import XCTest

final class InkTests: XCTestCase {
    func testInk() throws {
        let url = try XCTUnwrap(Bundle.module.url(forResource: "note", withExtension: "txt", subdirectory: "Raw"))
        XCTAssertEqual(try String(contentsOf: url), "note\n")
    }
}
