use crate::test_flow::{ChainHop, ContainerFacts, ContainerReferences, TemplatePart, Value};
use oxc_semantic::SymbolId;

fn refs_use(refs: &ContainerReferences, symbol: SymbolId) -> bool {
    refs.bindings.contains(&symbol)
        || refs.invoked_bindings.contains(&symbol)
        || refs.active_bindings.contains(&symbol)
        || refs.read_roots.contains(&symbol)
}

fn container_uses(container: &ContainerFacts, symbol: SymbolId) -> bool {
    refs_use(&container.references, symbol)
        || refs_use(&container.operations, symbol)
        || container
            .getters
            .as_deref()
            .is_some_and(|refs| refs_use(refs, symbol))
        || container
            .record
            .as_ref()
            .is_some_and(|record| record.iter().any(|(_, value)| uses_symbol(value, symbol)))
        || container
            .elements
            .as_ref()
            .is_some_and(|elements| elements.iter().any(|value| uses_symbol(value, symbol)))
}

fn template_uses(parts: &[TemplatePart], symbol: SymbolId) -> bool {
    parts.iter().any(|part| match part {
        TemplatePart::Substitution(Some(id)) => *id == symbol,
        _ => false,
    })
}

pub(in crate::test_flow::evaluate) fn uses_symbol(value: &Value, symbol: SymbolId) -> bool {
    match value {
        Value::Binding(id) | Value::RestItem(id, _) | Value::UrlPredicate(id, _) => *id == symbol,
        Value::NavigationStatus(page, reply) => *page == symbol || *reply == symbol,
        Value::Fallback(id, right) => *id == symbol || uses_symbol(right, symbol),
        Value::Navigation(call) => {
            uses_symbol(&call.callee, symbol)
                || call.args.iter().any(|arg| uses_symbol(arg, symbol))
        }
        Value::PureUnary { argument, .. } => uses_symbol(argument, symbol),
        Value::Binary { left, right, .. }
        | Value::Logical { left, right, .. }
        | Value::ComputedMember(left, right) => {
            uses_symbol(left, symbol) || uses_symbol(right, symbol)
        }
        Value::Conditional {
            test,
            consequent,
            alternate,
        } => {
            uses_symbol(test, symbol)
                || uses_symbol(consequent, symbol)
                || uses_symbol(alternate, symbol)
        }
        Value::OptionalChain(owner, hops) => {
            uses_symbol(owner, symbol)
                || hops.iter().any(|hop| match hop {
                    ChainHop::Computed { key, .. } => uses_symbol(key, symbol),
                    ChainHop::Static { .. } => false,
                })
        }
        Value::Member(owner, _) => uses_symbol(owner, symbol),
        Value::ConsoleLog(_, args) => args.iter().any(|arg| uses_symbol(arg, symbol)),
        Value::Call(callee, args, _) | Value::New(callee, args) => {
            uses_symbol(callee, symbol) || args.iter().any(|arg| uses_symbol(arg, symbol))
        }
        Value::Await(inner) | Value::Spread(inner) => uses_symbol(inner, symbol),
        Value::Callback(refs, _, _) => refs_use(refs, symbol),
        Value::PromiseAll(elements, _) => elements.iter().any(|item| uses_symbol(item, symbol)),
        Value::Template(refs, parts) => refs_use(refs, symbol) || template_uses(parts, symbol),
        Value::Container(container) => container_uses(container, symbol),
        Value::Dynamic(_)
        | Value::Import(_)
        | Value::This
        | Value::Boolean(_)
        | Value::Text(_)
        | Value::Number(_)
        | Value::OpaqueFixture
        | Value::Other => false,
    }
}
