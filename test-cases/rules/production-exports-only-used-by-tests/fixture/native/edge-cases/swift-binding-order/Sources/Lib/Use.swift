func variadicUse() {
    variadicSum(values: 1, 2)
}

func ifUse() {
    if let ifInit = ifInit() { _ = ifInit }
    if let ifElse = Optional(1) { _ = ifElse } else { _ = ifElse() }
    if let ifBody = Optional(1) { _ = ifBody }
    if let shortIf { _ = shortIf }
}

func guardUse() {
    guard let guardInit = guardInit() else { return }
    _ = guardInit
    guard let guardElse = Optional(1) else { _ = guardElse(); return }
    _ = guardElse
}

func loopUse() {
    while let whileInit = whileInit() { _ = whileInit; break }
    for forInit in forInit() { _ = forInit }
}

func closureUse() {
    let long = { [captureInit = captureInit()] in captureInit + 1 }
    let short = { [captureShort] in captureShort + 1 }
    _ = (long, short)
}

func patternUse() {
    switch switchSubject() {
    case let switchSubject: _ = switchSubject
    }
    do { try catchBody() } catch let catchBody { _ = catchBody }
}
