import XCTest
import BetaLib

final class BetaTests: XCTestCase {
    func testBeta() {
        XCTAssertEqual(BetaService.runBeta(), "beta")
    }
}
