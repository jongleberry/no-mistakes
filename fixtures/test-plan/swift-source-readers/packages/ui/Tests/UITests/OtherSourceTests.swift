import Foundation
import XCTest

final class OtherSourceTests: XCTestCase {
    func testOtherShellSourceExists() throws {
        let current = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        let candidate = current.appendingPathComponent("apps/shell/OtherShell.swift")
        let text = try String(contentsOf: candidate, encoding: .utf8)
        XCTAssertTrue(text.contains("OtherShell"))
    }
}
