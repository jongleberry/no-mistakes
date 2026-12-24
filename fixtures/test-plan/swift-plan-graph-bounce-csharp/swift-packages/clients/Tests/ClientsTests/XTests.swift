import XCTest
import Clients

final class XTests: XCTestCase {
    func testClients() {
        XCTAssertNotNil(ClientB())
        XCTAssertNotNil(ClientC())
    }
}
