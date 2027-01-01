import XCTest
@testable import Calc

final class CalcTests: XCTestCase {
    func testCalc() {
        XCTAssertEqual(calc(), 7)
    }
}
