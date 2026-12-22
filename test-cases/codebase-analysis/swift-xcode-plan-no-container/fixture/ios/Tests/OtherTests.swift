import XCTest
@testable import Other

final class OtherTests: XCTestCase {
    func testOther() {
        XCTAssertTrue(OtherService.run())
    }
}
