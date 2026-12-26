import Garden
import XCTest

final class SeedTests: XCTestCase {
    func testSeed() { XCTAssertEqual(String(describing: Seed.self), "Seed") }
}
