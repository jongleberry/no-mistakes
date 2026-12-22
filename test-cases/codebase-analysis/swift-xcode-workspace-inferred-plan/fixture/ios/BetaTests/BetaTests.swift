import XCTest
@testable import Beta

final class BetaTests: XCTestCase {
    func testPong() {
        XCTAssertTrue(BetaService.pong())
    }
}
