import XCTest
import CoreLib

final class CoreTests: XCTestCase {
    func testModel() {
        XCTAssertEqual(Model.value, 42)
    }
}
