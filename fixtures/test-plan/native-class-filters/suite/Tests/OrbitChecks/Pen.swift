import XCTest

@MainActor
final class PenChecks: InkBase {
    private func cap() -> Int { 1 }
    func testCap() throws { XCTAssertEqual(cap(), 1) }
}
