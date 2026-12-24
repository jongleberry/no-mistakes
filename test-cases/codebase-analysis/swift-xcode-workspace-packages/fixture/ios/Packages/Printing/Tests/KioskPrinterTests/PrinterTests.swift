import XCTest
@testable import KioskPrinter

final class PrinterTests: XCTestCase {
    func testLabel() {
        XCTAssertFalse(Printer().label().isEmpty)
    }
}
