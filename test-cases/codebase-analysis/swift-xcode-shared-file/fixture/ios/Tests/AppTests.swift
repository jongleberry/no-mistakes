import XCTest

final class AppTests: XCTestCase {
    func testApp() {
        XCTAssertEqual(AppMain.configVersion, 1)
    }
}
