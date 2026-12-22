import XCTest
@testable import App

final class SlowTests: XCTestCase {
    func testSlowRoute() {
        XCTAssertEqual(Router.route(), "/home")
    }
}
