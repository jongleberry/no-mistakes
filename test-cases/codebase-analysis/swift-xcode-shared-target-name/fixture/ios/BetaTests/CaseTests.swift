import XCTest
@testable import Beta

final class CaseTests: XCTestCase {
    func testFast() {
        XCTAssertTrue(BetaModel.run())
    }

    func testSlow() {
        XCTAssertTrue(BetaModel.run())
    }
}
