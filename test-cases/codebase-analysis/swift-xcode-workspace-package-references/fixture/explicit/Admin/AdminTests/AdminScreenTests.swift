import XCTest
@testable import Admin

final class AdminScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertFalse(AdminScreen().title().isEmpty)
    }
}
