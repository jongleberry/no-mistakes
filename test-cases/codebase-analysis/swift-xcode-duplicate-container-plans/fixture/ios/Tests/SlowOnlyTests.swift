import XCTest
import AppLib

final class SlowOnlyTests: XCTestCase {
    func testSlowOnly() {
        XCTAssertEqual(DuplicateCore.runCore(), 7)
    }
}
