import XCTest
@testable import Cart

final class CartTests: XCTestCase {
    func testItems() {
        XCTAssertEqual(Cart(items: ["tea"]).items, ["tea"])
    }
}
