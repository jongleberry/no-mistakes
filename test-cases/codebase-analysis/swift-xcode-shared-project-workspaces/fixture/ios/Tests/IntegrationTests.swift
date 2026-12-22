import XCTest
import SharedLib

final class IntegrationTests: XCTestCase {
    func testIntegration() {
        XCTAssertEqual(SharedCore.value(), 42)
    }
}
