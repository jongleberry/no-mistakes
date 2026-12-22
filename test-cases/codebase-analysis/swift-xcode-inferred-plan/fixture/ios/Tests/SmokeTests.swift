import XCTest
@testable import App

final class SmokeTests: XCTestCase {
    func testRoute() {
        XCTAssertEqual(Router.route(), "home")
    }
}
