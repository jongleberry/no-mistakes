import XCTest
import TestKit
@testable import Shop

final class ShopScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertFalse(ShopScreen().title().isEmpty)
    }
}
