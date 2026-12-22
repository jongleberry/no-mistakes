import XCTest
@testable import Alpha

final class AlphaTests: XCTestCase {
    func testPing() {
        XCTAssertTrue(AlphaService.ping())
    }
}
