import XCTest
@testable import Profile

final class ProfileCardTests: XCTestCase {
    func testInitials() {
        XCTAssertEqual(ProfileCard(initials: "AB").initials, "AB")
    }
}
