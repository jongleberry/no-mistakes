import XCTest
import App

final class AppTests: XCTestCase {
    func testModel() {
        XCTAssertEqual(Model.value, 42)
    }
}
