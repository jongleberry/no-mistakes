import XCTest

final class PrivateNameTests: XCTestCase {
    private struct Shadow {
        let hiddenHelper = "shadow"
        let localPiece = "shadow"
    }

    private struct LocalStub {
        func reset() {}
        func clearCache() {}
    }

    func testShadow() {
        let stub = LocalStub()
        stub.reset()
        stub.clearCache()
        let s = Shadow()
        XCTAssertEqual(s.hiddenHelper, "shadow")
        XCTAssertEqual(s.localPiece, "shadow")
    }
}
