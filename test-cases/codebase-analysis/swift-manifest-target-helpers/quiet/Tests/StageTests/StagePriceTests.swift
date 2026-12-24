import XCTest
@testable import Core

final class StagePriceTests: XCTestCase {
    func testPrice() {
        XCTAssertEqual(Price(cents: 100).cents, 100)
    }
}
