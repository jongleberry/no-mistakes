import Testing
import XCTest

@Suite(.enabled(if: isEnabled()))
struct DisabledSuite {
    @Test(.disabled("known issue"))
    func disabledTest() {}

    @Test
    func runsNormally() {}
}

final class LegacyTests: XCTestCase {
    func testSkip() throws {
        throw XCTSkip("not ready")
    }

    func testSkipIf() throws {
        try XCTSkipIf(true, "skip condition")
    }

    func testFakeSkipper() {
        FakeSkipper.XCTSkip()
    }
}

func siblingHelper() {
    XCTSkip("not inside a test")
}

final class FeatureTests: XCTestCase {
    func testAvailability() throws {
        if !isEnabled() { throw XCTSkip("offline") }
    }
}
