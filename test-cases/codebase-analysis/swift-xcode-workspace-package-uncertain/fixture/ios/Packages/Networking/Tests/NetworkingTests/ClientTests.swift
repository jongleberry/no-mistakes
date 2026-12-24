import XCTest
@testable import Networking

final class ClientTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Client().label().isEmpty)
    }
}
