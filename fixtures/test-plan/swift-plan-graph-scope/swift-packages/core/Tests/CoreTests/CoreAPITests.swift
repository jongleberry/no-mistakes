import XCTest
import CoreAPI

final class CoreAPITests: XCTestCase {
    func testApi() {
        XCTAssertEqual(ApiA().id, "a")
    }
}
