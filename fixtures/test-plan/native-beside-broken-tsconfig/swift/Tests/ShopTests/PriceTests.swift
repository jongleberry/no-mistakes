import Shop
import XCTest

final class PriceTests: XCTestCase {
    func testPrice() {
        XCTAssertEqual(price(), 7)
    }
}
