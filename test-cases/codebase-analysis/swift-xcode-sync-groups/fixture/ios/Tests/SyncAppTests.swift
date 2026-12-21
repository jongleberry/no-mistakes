import XCTest
@testable import SyncApp

final class SyncAppTests: XCTestCase {
    func testHelpers() {
        XCTAssertEqual(DualHelper.tag(), "dual")
        XCTAssertEqual(IncludedFromB.label(), "included-b")
    }
}
