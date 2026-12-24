import XCTest
@testable import Broken

final class BrokenScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertFalse(BrokenScreen().title().isEmpty)
    }
}
