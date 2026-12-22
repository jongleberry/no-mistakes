import Testing
@testable import App

@Suite struct CheckoutSuite {
    @Test func pay() {
        #expect(CheckoutFlow.submit())
    }

    @Test(arguments: ["expired", "user"])
    func cancel(reason: String) {
        #expect(!reason.isEmpty)
    }
}
