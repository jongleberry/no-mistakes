public protocol Renderable {
    var renderedTitle: String { get }
    func renderSummary() -> String
}

private protocol PrivateRenderable {
    var secretTitle: String { get }
    func secretSummary() -> String
}

public typealias BannerID = String
private typealias HiddenAlias = Int

public enum BannerKind {
    case info
    public var badge: String { "i" }
}

public macro traceBanner(_ value: String) = #externalMacro(module: "KitMacros", type: "TraceBanner")

public let (leftBound, rightBound) = ("L", "R")
