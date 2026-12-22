import XCTest
@testable import App

final class AppTests: XCTestCase {
    func testToken() {
        XCTAssertEqual(AppEntry.token(), "tok")
    }
}
