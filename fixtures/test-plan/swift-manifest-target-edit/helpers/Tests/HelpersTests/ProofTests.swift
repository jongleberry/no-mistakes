import XCTest

final class ProofTests: XCTestCase {
    func testProof() {
        #if !PROOF
        XCTFail("Expected manifest define")
        #endif
    }
}
