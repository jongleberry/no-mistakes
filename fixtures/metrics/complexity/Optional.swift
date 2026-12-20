func size(_ text: String?) -> Int {
    return text?.count ?? 0
}
func unwrap(_ value: Int?) -> Int {
    do {
        if case let .some(number) = value { return number }
    }
    return 0
}
