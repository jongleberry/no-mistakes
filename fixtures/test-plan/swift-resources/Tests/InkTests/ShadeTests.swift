import Foundation
import XCTest

final class ShadeTests: XCTestCase {
    func testShade() throws {
        let path = try XCTUnwrap(Bundle.module.url(forResource: "shade", withExtension: "txt"))
        XCTAssertEqual(try String(contentsOf: path), "blue\n")
    }
}
