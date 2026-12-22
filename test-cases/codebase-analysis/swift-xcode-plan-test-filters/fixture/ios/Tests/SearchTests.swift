import XCTest
@testable import App

final class SearchTests: XCTestCase {
    func testQuery() {
        XCTAssertEqual(SearchIndex.query(), 1)
    }
}
