import XCTest
import App

final class UITests: XCTestCase {
    func testUI() {
        XCTAssertEqual(LocalizedBanner.label(), "banner")
        XCTAssertEqual(SyncHelper.token(), "tok")
        XCTAssertEqual(PhaseHelper.code(), 1)
    }
}
