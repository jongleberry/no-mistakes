struct Reader {
    func load(value: Int) {
        print("load")
    }
    func load(value: String) {
        print("load")
    }
    init(_ value: Int) {
        print("init")
    }
    init(_ value: String) {
        print("init")
    }
    subscript(index: [Int]) -> Int {
        return 0
    }
    subscript(index: [String]) -> Int {
        return 0
    }
}
extension Reader {
    func load(from key: Int?) {
        print("extension")
    }
    func load(from key: String?) {
        print("extension")
    }
}
