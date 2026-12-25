import Vendor

final class Probe: VendorProbe {
    func testLink() throws { throw XCTSkip("this file does not import XCTest") }
}
