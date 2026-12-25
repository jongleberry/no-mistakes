import XCTest
@testable import IconSet

final class IconTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Icon().label().isEmpty)
    }
}
