import XCTest
import Foundation
import Clients

final class TTests: XCTestCase {
    func testClient() {
        XCTAssertNotNil(ClientB())
    }

    func testOther() async throws {
        var req = URLRequest(url: URL(string: "/api/other/1")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
