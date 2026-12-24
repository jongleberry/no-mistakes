import XCTest
@testable import Core

final class SlowPriceTests: XCTestCase {
    func testPrice() {
        XCTAssertEqual(Price(cents: 100).cents, 100)
    }
}
