import XCTest
@testable import Latin1Client

final class Latin1ApiClientTests: XCTestCase {
    func testLoad() {
        Latin1ApiClient().load()
    }
}
