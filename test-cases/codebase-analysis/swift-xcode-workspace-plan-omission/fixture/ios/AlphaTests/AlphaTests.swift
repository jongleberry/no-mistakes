import XCTest
import AlphaLib

final class AlphaTests: XCTestCase {
    func testAlpha() {
        XCTAssertEqual(AlphaService.runAlpha(), "alpha")
    }
}
