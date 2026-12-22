import XCTest
import SharedLib

final class UnitTests: XCTestCase {
    func testUnit() {
        XCTAssertEqual(SharedCore.value(), 42)
    }
}
