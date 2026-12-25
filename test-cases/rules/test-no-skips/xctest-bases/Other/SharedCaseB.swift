import XCTest

class SharedCase {}

final class PlainShared: SharedCase {
    func testPlain() throws { throw XCTSkip("the type in this file is the base") }
}

class LoopCase: Core.LoopCase {}

final class LoopTests: LoopCase {
    func testLoop() throws { throw XCTSkip("a base with the same name") }
}
