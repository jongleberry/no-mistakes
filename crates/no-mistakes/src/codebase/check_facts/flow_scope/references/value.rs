use super::{import, Emit, Role, SymbolId, Value};

pub(super) fn value(v: &Value, emit: &mut Emit<'_>, callees: &mut Vec<SymbolId>) {
    match v {
        Value::Import(reference)
        | Value::UrlPredicate(_, reference)
        | Value::Dynamic(Some(reference)) => {
            import(reference, Role::Assertion, emit);
        }
        Value::Fallback(_, owner)
        | Value::Member(owner, _)
        | Value::PureUnary {
            argument: owner, ..
        }
        | Value::Spread(owner)
        | Value::Await(owner) => {
            value(owner, emit, callees);
        }
        Value::OptionalChain(owner, hops) => {
            value(owner, emit, callees);
            for hop in hops {
                if let no_mistakes_playwright::test_flow::ChainHop::Computed { key, .. } = hop {
                    value(key, emit, callees);
                }
            }
        }
        Value::Binary { left, right, .. }
        | Value::Logical { left, right, .. }
        | Value::ComputedMember(left, right) => {
            value(left, emit, callees);
            value(right, emit, callees);
        }
        Value::Conditional {
            test,
            consequent,
            alternate,
        } => {
            value(test, emit, callees);
            value(consequent, emit, callees);
            value(alternate, emit, callees);
        }
        Value::PromiseAll(elements, _) | Value::ConsoleLog(_, elements) => {
            elements.iter().for_each(|el| value(el, emit, callees));
        }
        Value::Container(container) => {
            let fields = container.record.iter().flatten().map(|(_, f)| f);
            for item in container.elements.iter().flatten().chain(fields) {
                value(item, emit, callees);
            }
        }
        Value::Navigation(call) => {
            value(&call.callee, emit, callees);
            call.args.iter().for_each(|arg| value(arg, emit, callees));
        }
        Value::Call(callee, args, _) => {
            if let Value::Binding(symbol) = callee.as_ref() {
                callees.push(*symbol);
            }
            value(callee, emit, callees);
            args.iter().for_each(|arg| value(arg, emit, callees));
        }
        Value::New(callee, args) => {
            if let Value::Import(reference) = callee.as_ref() {
                import(reference, Role::Class, emit);
            }
            args.iter().for_each(|arg| value(arg, emit, callees));
        }
        Value::Dynamic(None)
        | Value::Binding(_)
        | Value::NavigationStatus(..)
        | Value::RestItem(..)
        | Value::This
        | Value::Boolean(_)
        | Value::Text(_)
        | Value::Number(_)
        | Value::Callback(..)
        | Value::Template(..)
        | Value::OpaqueFixture
        | Value::Other => {}
    }
}
