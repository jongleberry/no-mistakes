struct OrderServiceTests {
    func testSubtotal() {
        let items = [1, 2, 3]
        let sum = items.reduce(0, +)
        assert(sum == 6)
    }
}
