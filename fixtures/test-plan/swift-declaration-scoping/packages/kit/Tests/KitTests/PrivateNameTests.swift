import XCTest

final class PrivateNameTests: XCTestCase {
    private struct Shadow {
        let hiddenHelper = "shadow"
        let localPiece = "shadow"
    }

    func testShadow() {
        let s = Shadow()
        XCTAssertEqual(s.hiddenHelper, "shadow")
        XCTAssertEqual(s.localPiece, "shadow")
    }
}
