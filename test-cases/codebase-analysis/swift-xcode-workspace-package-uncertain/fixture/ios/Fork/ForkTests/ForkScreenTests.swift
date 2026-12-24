import XCTest
@testable import Fork

final class ForkScreenTests: XCTestCase {
    func testTitle() {
        XCTAssertFalse(ForkScreen().title().isEmpty)
    }
}
