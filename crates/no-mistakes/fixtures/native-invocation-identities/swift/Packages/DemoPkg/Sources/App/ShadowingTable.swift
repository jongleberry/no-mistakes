import SafeKit

public func nextAny() -> AnyObject? { return nil }
public func thrower() throws {}

public struct SwiftShadowingTable {
    let api: SafeKit.Client
    let error: SafeKit.Client

    public func shadowClosureTyped() {
        let _ = { (api: AnyObject) in api.send() }
    }

    public func shadowClosureUntyped() {
        let _ = { api in api.send() }
    }

    public func shadowClosureCapture() {
        let _ = { [weak api] in api.send() }
    }

    public func shadowWhileLet() {
        while let api = nextAny() {
            api.send()
            break
        }
    }

    public func shadowCatchExplicit() {
        do {
            try thrower()
        } catch let api {
            api.send()
        }
    }

    public func shadowCatchImplicit() {
        do {
            try thrower()
        } catch {
            error.send()
        }
    }

    public func shadowIfLet() {
        if let api = nextAny() {
            api.send()
        }
    }

    public func shadowGuardLet() {
        guard let api = nextAny() else { return }
        api.send()
    }

    public func shadowFor(items: [AnyObject]) {
        for api in items {
            api.send()
        }
    }

    public func shadowSwitch(opt: AnyObject?) {
        switch opt {
        case .some(let api):
            api.send()
        case .none:
            break
        }
    }

    public func shadowLocalLet(other: AnyObject) {
        let api = other
        api.send()
    }

    public func shadowTupleLet(pair: (AnyObject, AnyObject)) {
        let (api, other) = pair
        api.send()
        other.send()
    }

    public func shadowMultiLet(a: AnyObject, b: AnyObject) {
        let api = a, other = b
        api.send()
        other.send()
    }

    public func shadowParam(api: AnyObject) {
        api.send()
    }
}
