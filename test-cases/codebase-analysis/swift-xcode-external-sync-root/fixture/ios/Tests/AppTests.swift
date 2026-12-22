import XCTest
@testable import App

final class AppTests: XCTestCase {
    func testSharedHelper() {
        XCTAssertEqual(SharedHelper.value(), 42)
    }
}
