import XCTest
@testable import Shop

final class ShopScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertEqual(ShopScreen().title, "Shop")
    }
}
