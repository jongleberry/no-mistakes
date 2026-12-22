import Testing
@testable import App

@Suite struct CheckoutSuite {
    @Test func pay() {
        #expect(CheckoutFlow.submit())
    }

    @Test func cancel(reason: String) {
        #expect(!reason.isEmpty)
    }
}
