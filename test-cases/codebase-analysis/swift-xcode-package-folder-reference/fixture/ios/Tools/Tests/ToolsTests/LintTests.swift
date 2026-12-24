import XCTest
@testable import Tools

final class LintTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Lint().label().isEmpty)
    }
}
