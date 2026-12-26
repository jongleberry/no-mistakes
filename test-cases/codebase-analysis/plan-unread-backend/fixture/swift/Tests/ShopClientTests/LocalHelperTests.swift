import XCTest
@testable import ShopClient

final class LocalHelperTests: XCTestCase {
    func testLabel() {
        _ = LocalHelper().label()
    }
}
