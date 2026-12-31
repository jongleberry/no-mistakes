public struct Payload {
    public let body: String

    public init(body: String) {
        self.body = body
    }
}

public final class Counter {
    public private(set) var count: Int = 0
    private(set) var label: String = "init"
    fileprivate(set) var stage: Int = 1
    private var internalSecret: String = "s"

    fileprivate func internalAudit() -> Int {
        count + internalSecret.count
    }

    public func increment() {
        let step = 1
        count += step
    }

    public var computedLabel: String {
        let draft = label
        return draft
    }
}

public extension Counter {
    func resetCounter() {
        let zero = 0
        count = zero
    }
}

private extension Counter {
    func hiddenExtensionHelper() {}
}

public let defaultBanner = "Welcome"

func formatBanner(_ text: String) -> String {
    let trimmed = text
    return trimmed
}

private let privateBanner = "Hidden"

fileprivate func filePrivateBanner() -> String {
    "Hidden"
}

private struct PrivateBox {
    let boxValue: Int = 1
}
