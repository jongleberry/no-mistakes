import XCTest

final class HelperConsumerTests: XCTestCase {
    func testSharedHelper() {
        let record = SharedRecord()
        XCTAssertEqual(record.describeRecord(), "tok")
        XCTAssertEqual(makeSharedBanner(), "banner")
    }
}
