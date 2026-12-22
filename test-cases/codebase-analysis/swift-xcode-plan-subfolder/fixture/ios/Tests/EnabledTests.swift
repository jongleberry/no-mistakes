import XCTest
import AppLib

final class EnabledTests: XCTestCase {
    func testPing() {
        XCTAssertEqual(SubfolderCore.ping(), "pong")
    }
}
