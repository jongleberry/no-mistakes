import XCTest

final class FallbackConsumerTests: XCTestCase {
    private struct Holder {
        let helperFallbackToken = "x"
    }

    func testFallbackToken() {
        XCTAssertEqual(Holder().helperFallbackToken, "x")
    }
}
