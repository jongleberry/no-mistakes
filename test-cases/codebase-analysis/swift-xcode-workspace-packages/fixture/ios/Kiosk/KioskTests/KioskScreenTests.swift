import XCTest
@testable import Kiosk

final class KioskScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertFalse(KioskScreen().title().isEmpty)
    }
}
