import XCTest
@testable import App

final class EngineTests: XCTestCase {
    func testStart() {
        XCTAssertTrue(Engine.start())
    }
}
