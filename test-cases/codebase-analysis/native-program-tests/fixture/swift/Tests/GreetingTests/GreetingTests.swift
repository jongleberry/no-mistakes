import Greeting
import XCTest

final class GreetingTests: XCTestCase {
  func testGreeting() { XCTAssertEqual(greeting(), "hello") }
}
