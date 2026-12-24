import XCTest
@testable import Catalog

final class ProductTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Product().label().isEmpty)
    }
}
