import XCTest
@testable import Shop

final class ShopScreenTests: XCTestCase {
    func testPalette() {
        XCTAssertEqual(ShopScreen().palette.accent, "teal")
    }
}
