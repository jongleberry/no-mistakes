import XCTest

final class OutsideTests: VendorCase {
    func testFirst() {
        let price = readPrice()
        XCTAssertEqual(price, 3)
    }

    func testSecond() {
        let price = readPrice()
        XCTAssertEqual(price, 3)
    }
}

final class OutsideHelper: VendorHelper {
    func price() -> Int { 3 }
}

// no-mistakes-disable-next-line test-no-duplicate-bodies -- reviewed by hand
final class ReviewedTests: VendorCase {
    func testThird() {
        let price = readPrice()
        XCTAssertEqual(price, 3)
    }
}
