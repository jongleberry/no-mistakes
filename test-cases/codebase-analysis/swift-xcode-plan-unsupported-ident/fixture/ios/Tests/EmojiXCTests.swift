import XCTest
@testable import App

final class EmojiXCTests: XCTestCase {
    func testNormal() {
        XCTAssertTrue(Core.ok())
    }

    func `test🦊`() {
        XCTAssertTrue(Core.ok())
    }
}
