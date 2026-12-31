public struct TemplateFormatter {
    public func render(_ name: String) -> String {
        let greeting = "hi \({ let interpLocal = name; return interpLocal }())"
        let matcher = #/\{[a-z]+\}/#
        _ = matcher
        return greeting
    }

    public let afterTemplate: String = "ok"
}
