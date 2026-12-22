import XCTest
@testable import CoreKit

final class TokenTests: XCTestCase {
    func testMake() {
        XCTAssertEqual(Token.make(), "tok")
    }
}
