import XCTest

class SharedCase: XCTestCase {}

final class OwnSharedTests: SharedCase {
    func testOwn() throws { throw XCTSkip("the type in this file is the base") }
}
