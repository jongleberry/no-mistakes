import XCTest

final class PaperTests: XCTestCase {
    func testProof() {
        #if !PROOF
        XCTFail("Expected the manifest to enable proofing")
        #endif
    }
}
