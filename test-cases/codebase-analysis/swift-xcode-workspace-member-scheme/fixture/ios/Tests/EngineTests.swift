import XCTest
import EngineLib

final class EngineTests: XCTestCase {
    func testStart() {
        XCTAssertTrue(EngineCore.start())
    }
}
