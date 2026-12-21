func run(shadowed: Int) {
    let helper = 1
    _ = helper
    _ = shadowed
    encode(1)
}

func useLabel(label: Int) {}

func more() {
    if let ifBound = Optional(1) { _ = ifBound }
    guard let guardBound = Optional(1) else { return }
    _ = guardBound
    for forItem in [1] { _ = forItem }
    let g = { (closureArg: Int) in closureArg + 1 }
    _ = g
    func nested() {}
    nested()
    useLabel(label: 1)
    scale(1.5)
    opt(1)
    many(1, 2, 3)
    Lib.run { }
}
