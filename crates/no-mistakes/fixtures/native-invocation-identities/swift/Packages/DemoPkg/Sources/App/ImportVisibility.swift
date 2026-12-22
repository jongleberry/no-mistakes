import ReexportKit
import func RiskyKit.run

public func importVisibilityCalls() {
    _ = SharedRecord(v: 1)
    run()
    RiskyKit.run()
    _ = RiskyKit.Client()
}
