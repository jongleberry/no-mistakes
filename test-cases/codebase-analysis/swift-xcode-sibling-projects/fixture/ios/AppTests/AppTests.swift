import XCTest
@testable import App

final class AppTests: XCTestCase {
    func testStart() {
        XCTAssertEqual(AppMain.start(), "ok")
    }
}
