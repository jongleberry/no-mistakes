enum Totals {
    static let zero = 0
    static func sum(_ values: [Int]) -> Int {
        values.reduce(zero, +)
    }
}
