import XCTest
@testable import Screens

final class ScreenModelTests: XCTestCase {
    func testTitle() {
        let model = ScreenModel(title: "Hi")
        XCTAssertEqual(caption(""), "Untitled")
        XCTAssertEqual(model.title, "Hi")
    }
}
