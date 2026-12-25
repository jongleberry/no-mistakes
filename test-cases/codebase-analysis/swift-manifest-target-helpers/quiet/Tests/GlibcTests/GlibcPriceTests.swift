import XCTest
@testable import Core

final class GlibcPriceTests: XCTestCase {
    func testCents() {
        XCTAssertEqual(Price(cents: 5).cents, 5)
    }
}
