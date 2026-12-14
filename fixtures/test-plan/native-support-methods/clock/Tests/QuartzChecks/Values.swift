extension Legacy {
    func testInput() -> String { "sample" }
    func testExplicit() -> String { let text = "sample"; return text }
    func testSetupValue() -> String { print("setup"); return "sample" }
    func testCount() async throws -> Swift.Int { 1 }
    func testItems() -> [String] { [] }
    func testOptional() -> Int? { nil }
    func testPair() -> (Int, Bool) { (1, true) }
    func testMap() -> [String: Int] { [:] }
    func testBuilder() -> () -> String { { "sample" } }
    func testType() -> Int.Type { Int.self }
    func testDescription() -> any CustomStringConvertible { 1 }
    func testImplicit() -> String! { nil }
}
