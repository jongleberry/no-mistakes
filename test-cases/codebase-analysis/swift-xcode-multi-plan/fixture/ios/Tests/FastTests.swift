import XCTest
@testable import App

final class FastTests: XCTestCase {
    func testRoute() {
        XCTAssertEqual(Router.route(), "/home")
    }
}
