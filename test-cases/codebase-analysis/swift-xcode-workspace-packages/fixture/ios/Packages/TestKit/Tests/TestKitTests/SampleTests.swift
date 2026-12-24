import XCTest
@testable import TestKit

final class SampleTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Sample().label().isEmpty)
    }
}
