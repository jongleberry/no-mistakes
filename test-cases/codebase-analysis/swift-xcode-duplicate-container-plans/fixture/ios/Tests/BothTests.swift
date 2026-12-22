import XCTest
import AppLib

final class BothTests: XCTestCase {
    func testBoth() {
        XCTAssertEqual(DuplicateCore.runCore(), 7)
    }
}
