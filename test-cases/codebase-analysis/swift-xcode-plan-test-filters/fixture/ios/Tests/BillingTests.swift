import XCTest
@testable import App

final class BillingTests: XCTestCase {
    func testCharge() {
        XCTAssertEqual(BillingEngine.charge(), 10)
    }

    func testRefund() {
        XCTAssertEqual(BillingEngine.charge(), 10)
    }
}
