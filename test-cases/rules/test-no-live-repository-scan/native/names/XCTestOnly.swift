import XCTest

final class XCTestOnlyTests: XCTestCase {
    func testScans() throws {
        let fm = FileManager.default
        _ = try fm.contentsOfDirectory(atPath: fm.currentDirectoryPath)
        _ = try fm.contentsOfDirectory(atPath: "fixtures/sample")
    }
}
