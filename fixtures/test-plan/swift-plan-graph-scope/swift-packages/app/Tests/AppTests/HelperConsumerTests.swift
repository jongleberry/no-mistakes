import XCTest

final class HelperConsumerTests: XCTestCase {
    func testHelper() {
        XCTAssertEqual(makeSampleScreen(), "sample")
    }
}
