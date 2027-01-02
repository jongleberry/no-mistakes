import XCTest
import Screens

final class ScreenModelTests: XCTestCase {
    func testTitle() {
        let model = ScreenModel(title: "Hi")
        XCTAssertEqual(model.title, "Hi")
    }
}
