import XCTest
import OtherLib

final class OtherTests: XCTestCase {
    func testModel() {
        XCTAssertEqual(Model.value, 42)
    }
}
