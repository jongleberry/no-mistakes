protocol Local { func needed() }
struct Loose: Local, Codable {
    var first = 0, second = 0
    func needed() {}
    func spareLoose() {}
}
struct Unknown: Remote { func uncertain() {} }
