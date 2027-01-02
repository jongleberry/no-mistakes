import Foundation
import XCTest

func repoURL(_ relative: String) -> URL {
    return URL(fileURLWithPath: relative)
}

final class LocalUrlReaderTests: XCTestCase {
    func testReadsRoutingSourceViaLocalURL() throws {
        let url = repoURL("apps/shell/Routing.swift")
        let source = try String(contentsOf: url, encoding: .utf8)
        XCTAssertTrue(source.contains("/home"))
    }
}
