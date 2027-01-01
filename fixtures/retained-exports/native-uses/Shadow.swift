protocol Codable { func encodeLocal() }
struct Shadow: Codable {
    var ignored = 0
    func encodeLocal() {}
}
