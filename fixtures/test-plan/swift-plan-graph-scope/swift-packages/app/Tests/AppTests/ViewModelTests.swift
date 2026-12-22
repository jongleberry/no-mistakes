import XCTest
import AppFeature

final class ViewModelTests: XCTestCase {
    func testViewModel() {
        XCTAssertEqual(ScreenA().title, "a")
    }
}
