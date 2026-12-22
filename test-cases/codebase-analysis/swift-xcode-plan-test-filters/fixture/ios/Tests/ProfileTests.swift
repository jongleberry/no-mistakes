import XCTest
@testable import App

final class ProfileTests: XCTestCase {
    func testLoad() {
        XCTAssertEqual(ProfileStore.load(), "ok")
    }
}
