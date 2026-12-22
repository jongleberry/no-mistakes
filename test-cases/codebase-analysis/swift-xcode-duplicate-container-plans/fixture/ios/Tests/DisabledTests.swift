import XCTest
import AppLib

final class DisabledTests: XCTestCase {
    func testDisabled() {
        XCTAssertEqual(DuplicateCore.runCore(), 7)
    }
}
