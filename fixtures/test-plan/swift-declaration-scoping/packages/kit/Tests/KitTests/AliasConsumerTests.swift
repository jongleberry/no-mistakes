import XCTest

final class AliasConsumerTests: XCTestCase {
    func testAlias() {
        XCTAssertEqual(SharedRecord().describeAlias(), "tok")
    }
}
