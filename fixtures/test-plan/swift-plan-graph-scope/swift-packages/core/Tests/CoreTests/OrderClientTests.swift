import XCTest
import CoreAPI

final class OrderClientTests: XCTestCase {
    func testOrderClient() {
        let client = OrderClient()
        XCTAssertNotNil(client)
    }
}
