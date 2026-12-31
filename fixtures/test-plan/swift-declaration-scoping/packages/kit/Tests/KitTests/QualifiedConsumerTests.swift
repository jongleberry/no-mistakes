import XCTest

final class QualifiedConsumerTests: XCTestCase {
    func testQualified() {
        XCTAssertEqual(SharedRecord().aliasLabel(), "record")
        XCTAssertEqual(Outer.Inner().nestedLabel(), "nested")
    }

    #if !LOCAL_ONLY
    func testConditional() {
        XCTAssertEqual(ConditionalRecord().conditionalLabel(), "active")
    }
    #endif
}
