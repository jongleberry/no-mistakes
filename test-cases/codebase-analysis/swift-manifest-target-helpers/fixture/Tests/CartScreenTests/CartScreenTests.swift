import XCTest
@testable import CartScreen

final class CartScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertEqual(CartScreen(title: "Cart").title, "Cart")
    }
}
