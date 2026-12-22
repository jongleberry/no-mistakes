import XCTest
import AppFeature

final class ScreenTests: XCTestCase {
    func testScreen() {
        XCTAssertEqual(ScreenB().title, "b")
    }
}
