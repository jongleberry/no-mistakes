import Testing
@testable import App

@Suite struct EmojiSuite {
    @Test func normal() {
        #expect(Core.ok())
    }

    @Test func 🦊() {
        #expect(Core.ok())
    }
}
