import XCTest
@testable import Alpha

final class CaseTests: XCTestCase {
    func testFast() {
        XCTAssertTrue(AlphaModel.run())
    }

    func testSlow() {
        XCTAssertTrue(AlphaModel.run())
    }
}
