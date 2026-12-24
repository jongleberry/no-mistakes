import XCTest
@testable import Images

final class ThumbnailTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Thumbnail().label().isEmpty)
    }
}
