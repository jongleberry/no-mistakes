import XCTest
@testable import Admin

final class AdminScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertEqual(AdminScreen().title, "Admin")
    }
}
