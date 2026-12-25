import XCTest

final class OutsideTests: VendorCase {
    func testOne() throws { throw XCTSkip("base in another package") }
    func testTwo() throws { throw XCTSkip("one advisory for the class") }
}

extension VendorTests {
    func testThree() throws { throw XCTSkip("type in another package") }
}

class MiddleCase: Vendor.PlainHelper {}

final class IndirectTests: MiddleCase {
    func testFour() throws { throw XCTSkip("through a selected class") }
}

final class SharedNameTests: SharedCase {
    func testFive() throws { throw XCTSkip("two types of this name") }
}

// no-mistakes-disable-next-line test-no-skips -- reviewed by hand
final class ReviewedTests: VendorCase {
    func testSix() throws { throw XCTSkip("suppressed") }
}

final class ConditionalTests: VendorCase {
    func testSeven() throws { try XCTSkipIf(true, "conditional") }
}
