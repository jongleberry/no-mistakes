import XCTest
@testable import App

final class SlowTests: XCTestCase {
    func testSlow() {
        XCTAssertEqual(Router.route(), "/")
    }
}
