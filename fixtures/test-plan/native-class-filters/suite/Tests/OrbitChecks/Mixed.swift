import XCTest
import Testing

final class DawnChecks: XCTestCase {
    func testDawn() {}
}

@Test func dusk() {}

@Suite struct LunarChecks {
    @Test(arguments: [1, 2])
    func phase(_ day: Int) {}
}

@Test(arguments: [1, 2])
func eclipse(_ day: Int) {}
