import XCTest

final class UnitTests: XCTestCase {
    func testUnit() {
        XCTAssertEqual(SyncHelper.token(), "tok")
        XCTAssertEqual(PhaseHelper.code(), 1)
    }
}
