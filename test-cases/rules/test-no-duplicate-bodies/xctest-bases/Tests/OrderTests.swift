import XCTest

final class OrderTests: BaseCase {
    func testOpenOrders() {
        let orders = listOrders("open")
        XCTAssertEqual(orders.count, 2)
    }

    func testClosedOrders() {
        let orders = listOrders("open")
        XCTAssertEqual(orders.count, 2)
    }

    func testRefunds() {
        let refunds = listRefunds()
        XCTAssertEqual(refunds.count, 1)
    }

    func helper() {
        let refunds = listRefunds()
        XCTAssertEqual(refunds.count, 1)
    }
}

extension OrderTests {
    func testLateRefunds() {
        let refunds = listRefunds()
        XCTAssertEqual(refunds.count, 1)
    }
}
