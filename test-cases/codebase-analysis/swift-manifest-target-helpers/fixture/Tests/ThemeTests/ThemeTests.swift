import XCTest
@testable import Icons
@testable import Theme

final class ThemeTests: XCTestCase {
    func testAccent() {
        XCTAssertEqual(Theme(accent: "teal").accent, "teal")
        XCTAssertEqual(Icon(name: "bag").name, "bag")
    }
}
