import Foundation
import XCTest

final class RunTests: XCTestCase {
  func testRun() throws {
    let process = Process()
    let output = Pipe()
    process.executableURL = URL(fileURLWithPath: ".build/debug/greet")
    process.standardOutput = output
    try process.run()
    let text = String(decoding: output.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    XCTAssertEqual(text, "hello\n")
  }
}
