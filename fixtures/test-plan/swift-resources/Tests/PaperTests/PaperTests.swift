import Foundation
import XCTest

final class PaperTests: XCTestCase {
    func testSize() throws {
        let path = try XCTUnwrap(Bundle.module.url(forResource: "size", withExtension: "txt"))
        XCTAssertEqual(try String(contentsOf: path), "A4\n")
    }
}
