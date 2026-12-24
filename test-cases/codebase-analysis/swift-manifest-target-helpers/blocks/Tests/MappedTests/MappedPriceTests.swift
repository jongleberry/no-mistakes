import XCTest
@testable import Core

final class MappedPriceTests: XCTestCase {
    func testPrice() {
        XCTAssertEqual(Price(cents: 100).cents, 100)
    }
}
