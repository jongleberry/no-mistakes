import Testing

struct DupSuite {
    @Test
    func first() {
        let a = 1
        let b = a + 2
        #expect(b == 3)
    }

    @Test
    func second() {
        let a = 1
        let b = a + 2
        #expect(b == 3)
    }

    @Test(arguments: [1, 2])
    func parameterized(v: Int) {
        let a = 1
        let b = a + 2
        #expect(b == 3)
    }

    func helper() {
        let a = 1
        let b = a + 2
        #expect(b == 3)
    }
}
