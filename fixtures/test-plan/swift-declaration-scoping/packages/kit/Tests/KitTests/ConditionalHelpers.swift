#if LOCAL_ONLY
private struct ConditionalRecord {}
#else
struct ConditionalRecord {}
#endif

extension ConditionalRecord {
    func conditionalLabel() -> String { "active" }
}

struct Outer {
    struct Inner {}
}

private struct Inner {}

extension Outer.Inner {
    func nestedLabel() -> String { "nested" }
}

private enum LocalNamespace {
    typealias Record = SharedRecord
}

extension LocalNamespace.Record {
    func aliasLabel() -> String { "record" }
}

private struct AfterCondition {}

extension AfterCondition {
    func stillHidden() {}
}
