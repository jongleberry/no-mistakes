import XCTest

@MainActor
final class OtherChecks: InkBase {
    func testColor() {}
}

func sharedColor() -> String { "blue" }
