import XCTest
@testable import AcmeApp

final class RouterTests: XCTestCase {
    func testRoute() {
        XCTAssertEqual(AppRouter().route(), "ok")
    }
}
