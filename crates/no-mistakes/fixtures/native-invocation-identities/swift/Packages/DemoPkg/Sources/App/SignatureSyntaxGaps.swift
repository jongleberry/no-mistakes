import SafeKit
import RiskyKit

public class ClassSigHost {
    public func brokenSig(_ x: Int) -> {
        SafeKit.run()
    }

    public func healthySibling() {
        RiskyKit.run()
    }
}

public struct StructSigHost {
    public func brokenSig(_ x: Int) -> {
        SafeKit.run()
    }

    public func healthySibling() {
        RiskyKit.run()
    }
}

public enum EnumSigHost {
    case one

    public func brokenSig(_ x: Int) -> {
        SafeKit.run()
    }

    public func healthySibling() {
        RiskyKit.run()
    }
}

public actor ActorSigHost {
    public func brokenSig(_ x: Int) -> {
        SafeKit.run()
    }

    public func healthySibling() {
        RiskyKit.run()
    }
}

public struct ExtSigBase {}

public extension ExtSigBase {
    func brokenSig(_ x: Int) -> {
        SafeKit.run()
    }

    func healthySibling() {
        RiskyKit.run()
    }
}

public func nestedSigHost() {
    func brokenNested(_ x: Int) -> {
        SafeKit.run()
    }

    func healthyNested() {
        RiskyKit.run()
    }

    brokenNested(1)
    healthyNested()
}

public struct ClosureMethodSigHost {
    public func brokenClosure() {
        SafeKit.run()
        let cb = { (x: Int) in
            SafeKit.run()
            let broken =
        }
        cb(1)
    }

    public func healthySibling() {
        RiskyKit.run()
    }
}

public struct BodyMethodGapHost {
    public func brokenBody() {
        SafeKit.run()
        let broken =
    }

    public func healthySibling() {
        RiskyKit.run()
    }
}

public func healthyTopLevel() {
    RiskyKit.run()
}
