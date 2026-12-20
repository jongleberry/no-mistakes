func pick(_ value: Int?) -> Int {
    let map = { (n: Int) in n > 0 ? n : 0 }
    guard let number = value else { return 0 }
    switch number {
    case 1: return map(value ?? 0)
    default: return 0
    }
}
func plain() -> String { "guard && ??" }
