import SafeKit
import RiskyKit

public func siblingIfElseLocalFns(_ flag: Bool) {
    if flag {
        func helper() {
            SafeKit.run()
        }
        helper()
    } else {
        func helper() {
            RiskyKit.run()
        }
        helper()
    }
}

public func siblingSwitchLocalFns(_ code: Int) {
    switch code {
    case 0:
        func helper() {
            SafeKit.run()
        }
        helper()
    default:
        func helper() {
            RiskyKit.run()
        }
        helper()
    }
}

public func nestedSiblingLocalFns(_ flag: Bool) {
    if flag {
        func outer() {
            func leaf() {
                SafeKit.run()
            }
            leaf()
        }
        outer()
    } else {
        func outer() {
            func leaf() {
                RiskyKit.run()
            }
            leaf()
        }
        outer()
    }
}

public func shadowedOuterLocalFn(_ flag: Bool) {
    func helper() {
        SafeKit.run()
    }
    if flag {
        func helper() {
            RiskyKit.run()
        }
        helper()
    }
    helper()
}

public func overloadedSameBlockLocalFns() {
    func helper(_ value: Int) {
        let _ = value
        SafeKit.run()
    }
    func helper(_ label: String) {
        let _ = label
        RiskyKit.run()
    }
    helper(1)
}

public func siblingDoCatchLocalFns() {
    do {
        func helper() {
            SafeKit.run()
        }
        helper()
    } catch {
        func helper() {
            RiskyKit.run()
        }
        helper()
    }
}

public struct ScopedMethodHost {
    public func helper() {
        SafeKit.run()
    }

    public func runBranches(_ flag: Bool) {
        if flag {
            func helper() {
                RiskyKit.run()
            }
            helper()
        } else {
            helper()
        }
    }
}
