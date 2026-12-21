import Foundation
import SafeKit
import RiskyKit

typealias SafeAlias = SafeKit.Client
typealias RiskyAlias = RiskyKit.Client

public func sameNameAndAliases() {
    SafeKit.run()
    RiskyKit.run()
    Foundation.Process.run()
}

public func repeatedCalls() {
    RiskyKit.run(); RiskyKit.run()
}

public func receiverSafe() {
    let client = SafeAlias()
    client.send()
}

public func receiverRisky() {
    let client = RiskyAlias()
    client.send()
}

public func shadowedCall(run: () -> Void) {
    run()
    func localHelper() {}
    localHelper()
}

public func nonCallReferences() {
    let _fnRef = RiskyKit.run
    let client = RiskyAlias()
    let _methodRef = client.send
}
