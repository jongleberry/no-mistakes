import SafeKit
import RiskyKit

public func nestedLocalGapHost(_ flag: Bool) {
    if flag {
        func outerLocal() {
            func brokenLeaf() {
                SafeKit.run()
                let broken = (
            }
            func healthyLeaf() {
                RiskyKit.run()
            }
            brokenLeaf()
            healthyLeaf()
        }
        outerLocal()
    }
}

public func siblingLocalGapHost(_ flag: Bool) {
    if flag {
        func helper() {
            SafeKit.run()
            let broken = (
        }
        helper()
    } else {
        func helper() {
            RiskyKit.run()
        }
        helper()
    }
}

public func closureInLocalGapHost(_ flag: Bool) {
    if flag {
        func helper() {
            SafeKit.run()
            let cb = {
                let broken = (
            }
            cb()
        }
        helper()
    } else {
        func helper() {
            RiskyKit.run()
        }
        helper()
    }
}

public struct MethodLocalGapHost {
    public func run(_ flag: Bool) {
        if flag {
            func helper() {
                SafeKit.run()
                let broken = (
            }
            helper()
        } else {
            func helper() {
                RiskyKit.run()
            }
            helper()
        }
    }
}

public func unnameableLocalGapHost() {
    func () {
        SafeKit.run()
    }
    func healthyAfterUnnameable() {
        RiskyKit.run()
    }
    healthyAfterUnnameable()
}
