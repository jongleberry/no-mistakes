import func CoreA.ambig
import func CoreB.ambig

public func globalCondTarget() -> Bool { true }

public func conditionIfLet(_ cb: (() -> Bool)?) {
    if let globalCondTarget = cb, globalCondTarget() {
        _ = globalCondTarget()
    } else {
        _ = globalCondTarget()
    }
}

public func conditionGuardLet(_ cb: (() -> Bool)?) {
    guard let globalCondTarget = cb, globalCondTarget() else {
        _ = globalCondTarget()
        return
    }
    _ = globalCondTarget()
}

public func conditionWhileLet(_ cb: (() -> Bool)?) {
    while let globalCondTarget = cb, globalCondTarget() {
        _ = globalCondTarget()
        break
    }
}

public struct MultiInit {
    public init() {}
    public init(_ x: Int) {}
}

public func globalOverloadTarget() {}

public struct OverloadedRunner {
    public func globalOverloadTarget() {}
    public func globalOverloadTarget(_ x: Int) {}

    public func callBareOverloaded() {
        globalOverloadTarget()
    }
}

public func callAmbiguousInitsAndScopedImports() {
    _ = MultiInit()
    _ = App.MultiInit()
    ambig()
}
