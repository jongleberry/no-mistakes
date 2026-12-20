public struct Greeter {}

public class GreeterClient {}

public protocol GreetingProtocol {}

public enum GreetingTone {
    case warm
}

public typealias GreetingAlias = String

public func formatGreeting(_ name: String) -> String {
    return name
}

public func unusedSwiftFunc() {}

public func stringOnlySwiftFunc() {}

public let defaultPrefix = "Hi"

public var currentTone = "warm"

public macro greetingMacro(_ text: String) = #externalMacro(module: "M", type: "T")
