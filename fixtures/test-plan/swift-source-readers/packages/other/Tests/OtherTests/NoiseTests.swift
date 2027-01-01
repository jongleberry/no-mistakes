import XCTest

final class NoiseTests: XCTestCase {
    func testPlainMentionIsIgnored() {
        let path = "apps/shell/Routing.swift"
        XCTAssertTrue(path.contains("Routing.swift"))
    }
}
