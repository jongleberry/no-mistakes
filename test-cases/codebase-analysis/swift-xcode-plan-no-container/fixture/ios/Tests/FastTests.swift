import XCTest
@testable import App

final class FastTests: XCTestCase {
    func testFast() {
        XCTAssertEqual(Router.route(), "/")
    }
}
