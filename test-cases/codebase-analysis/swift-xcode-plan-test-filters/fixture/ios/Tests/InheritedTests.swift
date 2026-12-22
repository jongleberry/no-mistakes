import XCTest
@testable import App

final class InheritedTests: CustomBaseTestCase {
    func testSub() {
        XCTAssertEqual(InheritedHelper.value(), 42)
    }
}
