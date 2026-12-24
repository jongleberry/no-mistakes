import XCTest
@testable import ThemeOld

final class OldPaletteTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(OldPalette().label().isEmpty)
    }
}
