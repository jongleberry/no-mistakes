import Foundation
import XCTest

final class ReadingTests: XCTestCase {
    func testReads() throws {
        XCTAssertNotNil(try decode("Inputs/Wrapped.swift"))
        XCTAssertNotNil(legacy("Inputs/Legacy.swift"))
        _ = try readLabelled()
        _ = try readLabelled(from: "Inputs/Label.swift")
        _ = try throughDelegate("Inputs/Delegate.swift")
        _ = try NSString(contentsOf: locate("Inputs/Throw.swift"), encoding: String.Encoding.utf8.rawValue)
        _ = display("Inputs/Other.swift")
        _ = describe("Inputs/Other.swift")
    }
}
