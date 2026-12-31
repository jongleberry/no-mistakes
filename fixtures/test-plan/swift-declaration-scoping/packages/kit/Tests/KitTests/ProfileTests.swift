import XCTest
import Kit

final class ProfileTests: XCTestCase {
    private func makeFixture() -> String {
        "profile"
    }

    func testProfile() {
        let payload = Payload(body: makeFixture())
        XCTAssertEqual(payload.body, "profile")
    }
}
