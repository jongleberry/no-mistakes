import XCTest
import Kit

final class BillingTests: XCTestCase {
    private func makeFixture() -> String {
        "ok"
    }

    fileprivate var scratchNote = "note"

    private struct LocalStub {
        let stubValue = 1
    }

    func testBilling() {
        let body = makeFixture()
        let stub = LocalStub()
        _ = (scratchNote, stub.stubValue)
        XCTAssertEqual(Payload(body: body).body, "ok")
    }
}
