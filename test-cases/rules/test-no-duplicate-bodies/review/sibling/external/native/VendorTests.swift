import XCTest

final class VendorTests: VendorCase {
    func testTotal() {
        let total = readTotal()
        XCTAssertEqual(total, 1)
    }
}
