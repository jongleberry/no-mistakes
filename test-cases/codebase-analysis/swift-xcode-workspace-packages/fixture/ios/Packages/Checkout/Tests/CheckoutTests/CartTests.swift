import XCTest
@testable import Checkout

final class CartTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Cart().label().isEmpty)
    }
}
