import XCTest
@testable import Theme

final class PaletteTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Palette().label().isEmpty)
    }
}
