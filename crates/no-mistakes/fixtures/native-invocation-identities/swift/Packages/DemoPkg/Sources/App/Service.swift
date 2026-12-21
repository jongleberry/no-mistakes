import Foundation
import SafeKit
import RiskyKit
import func RiskyKit.run

typealias SafeAlias = SafeKit.Client
typealias RiskyAlias = RiskyKit.Client

public struct LocalService {
    let fieldClient: SafeKit.Client

    public init(fieldClient: SafeKit.Client) {
        self.fieldClient = fieldClient
    }

    public func helper() {}

    public func callMembers(paramClient: RiskyKit.Client) {
        self.helper()
        helper()
        fieldClient.send()
        paramClient.send()
        SafeKit.Client().send()
        let _ = SafeKit.Client.init()
        let _ = { (x: Int) in self.helper() }
        run()
    }
}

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
