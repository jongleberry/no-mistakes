import XCTest

final class DirectTests: XCTestCase {
    func testDirect() throws { throw XCTSkip("direct") }
}

final class OrderTests: BaseCase {
    func testOrders() throws { throw XCTSkip("subclass") }
}

final class ItemTests: GenericCase<Int>, Fetching {
    func testItems() throws { throw XCTSkip("generic base") }
}

final class AliasTests: AppCase {
    override func setUpWithError() throws { throw XCTSkip("alias base") }
}

extension DirectTests {
    func testInExtension() throws { throw XCTSkip("extension") }
}
