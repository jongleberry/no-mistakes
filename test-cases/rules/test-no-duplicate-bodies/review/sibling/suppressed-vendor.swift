import XCTest

// no-mistakes-disable-next-line test-no-duplicate-bodies: base is in another package
final class VendorTests: VendorCase {
    func testTotal() {
        let total = readTotal()
        XCTAssertEqual(total, 1)
    }
}
