import SafeKit
import RiskyKit
import func RiskyKit.run

public struct Outer {
    public struct Inner {
        public init() {}
    }
}

typealias InnerAlias = Outer.Inner

public struct Holder {
    public let inner: Holder
    public func format() {}
}

public func getHandler() -> (() -> Void) { return {} }
public func getClient() -> SafeKit.Client { return SafeKit.Client() }

public func nestedTypealiasCtor() {
    let _ = InnerAlias()
}

public func unrecognizedSwiftCalls() {
    (getHandler())()
    getClient().send()
}

public struct ChainOwner {
    let nested: Holder

    public func localChains(customer: Holder, RiskyKit: Holder) {
        customer.inner.format()
        RiskyKit.inner.format()
        self.nested.inner.format()
    }
}

public func swiftPatternShadowing(cb: (() -> Void)?, cbs: [() -> Void]) {
    if let run = cb {
        run()
    } else {
        run()
    }
    for run in cbs {
        run()
    }
    switch cb {
    case .some(let run):
        run()
    case .none:
        run()
    }
}

public func swiftGuardShadowing(cb: (() -> Void)?) {
    guard let run = cb else {
        run()
        return
    }
    run()
}
