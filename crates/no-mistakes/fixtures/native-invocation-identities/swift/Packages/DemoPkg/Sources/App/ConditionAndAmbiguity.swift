import SafeKit
import RiskyKit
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

public struct PlainRecord {
    public let id: Int
}

#if DEBUG
public struct DupSameScope {}
#else
public struct DupSameScope {}
#endif

public struct ShadowedRecord {
    public let outer: Int
}

public struct OuterHost {
    public struct ShadowedRecord {
        public let inner: Int
    }

    public func makeNestedShadowed() {
        _ = ShadowedRecord(inner: 1)
    }
}

public func callAmbiguousInitsAndScopedImports() {
    _ = MultiInit()
    _ = App.MultiInit()
    ambig()
}

public func callTypeLookupBranches() {
    _ = PlainRecord(id: 1)
    _ = MissingRecord()
    _ = DupSameScope()
    _ = SharedRecord(v: 1)
}
