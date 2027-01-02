import Foundation
import UI
import XCTest

final class ThemeTests: XCTestCase {
    func testTheme() throws {
        let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
        let file = root.appendingPathComponent("data/theme.json")
        let text = try String(contentsOf: file, encoding: .utf8)
        XCTAssertFalse(text.isEmpty)
    }
}
