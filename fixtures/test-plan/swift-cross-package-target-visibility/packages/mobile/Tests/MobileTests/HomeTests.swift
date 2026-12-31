import XCTest
import Mobile
import Strings

final class HomeTests: XCTestCase {
    func testHeading() {
        XCTAssertEqual(HomeView.heading(), Catalog.title)
    }
}
