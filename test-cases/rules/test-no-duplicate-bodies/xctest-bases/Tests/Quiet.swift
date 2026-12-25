import XCTest

final class Probe: PlainHelper {
    func testFirst() {
        let state = readState()
        record(state)
    }

    func testSecond() {
        let state = readState()
        record(state)
    }
}

extension XCTestCase {
    func testShared() {
        let state = readState()
        record(state)
    }
}
