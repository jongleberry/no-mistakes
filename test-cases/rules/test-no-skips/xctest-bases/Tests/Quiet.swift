import Testing
import XCTest

struct Payload: Codable {
    func testValue() throws { throw XCTSkip("a struct is no XCTest class") }
}

final class Recorder: NSObject {
    func testSignal() throws { throw XCTSkip("NSObject is no XCTest class") }
}

final class Client: Fetching {
    func testConnection() throws { throw XCTSkip("the protocol is declared here") }
}

final class Helper: PlainHelper {
    func testInput() throws { throw XCTSkip("the base is a plain class") }
}

extension XCTestCase {
    func skipOnCI() throws { throw XCTSkip("a helper") }
    func testEveryCase() throws { throw XCTSkip("not a test of any subclass") }
}

final class CleanVendorTests: VendorCase {
    func testWithoutSkip() { XCTAssertTrue(true) }
    func helper() throws { throw XCTSkip("a helper") }
}

@Suite
struct SwiftTestingSuite {
    @Test func runs() {}
}
