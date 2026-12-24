import XCTest
@testable import Login

final class LoginFormTests: XCTestCase {
    func testEmail() {
        XCTAssertEqual(LoginForm(email: "a@example.com").email, "a@example.com")
    }
}
