import XCTest

@MainActor
final class SharedChecks: InkBase {
    static func makeInk() -> Int { 1 }
    func testInk() { XCTAssertEqual(Self.makeInk(), 1) }
}
