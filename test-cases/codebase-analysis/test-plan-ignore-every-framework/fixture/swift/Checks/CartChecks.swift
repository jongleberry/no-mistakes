import XCTest

@testable import Cart

final class CartChecks: XCTestCase {
    func testSize() {
        XCTAssertEqual(size, 2)
    }
}
