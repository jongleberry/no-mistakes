import XCTest

final class InkTests: XCTestCase {
    func testProof() {
        #if !PROOF
        XCTFail("Expected the manifest to enable proofing")
        #endif
    }
}
