import XCTest
import Beta

final class Use: XCTestCase {
    func testRead() { XCTAssertEqual(Beta.value, 7) }
}
