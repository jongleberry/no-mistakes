import XCTest
@testable import Money

final class PriceTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Price().label().isEmpty)
    }
}
