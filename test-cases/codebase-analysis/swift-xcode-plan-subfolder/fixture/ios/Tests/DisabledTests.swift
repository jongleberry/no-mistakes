import XCTest
import AppLib

final class DisabledTests: XCTestCase {
    func testDisabled() {
        XCTAssertEqual(SubfolderCore.ping(), "pong")
    }
}
