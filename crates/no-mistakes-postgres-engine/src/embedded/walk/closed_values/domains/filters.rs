use super::{
    deferred::List, filtered, imported::ImportKind, unwrap_ts_wrappers, BindingPattern, Expression,
    Program,
};
use crate::fx::{FxHashMap, FxHashSet};

mod predicate;
pub(in crate::embedded::walk) use predicate::Predicate;
pub(super) use predicate::OBJECT;

// Save the comparison, never the callback or the parsed file.
fn chain(mut expr: &Expression<'_>) -> Option<List> {
    let name = filtered::root(expr)?.to_owned();
    let mut predicates = Vec::new();
    while let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let Expression::ArrowFunctionExpression(arrow) = call.arguments.first()?.as_expression()?
        else {
            return None;
        };
        let param = arrow.params.items.first()?;
        let BindingPattern::BindingIdentifier(id) = &param.pattern else {
            return None;
        };
        if member.optional || call.optional || param.initializer.is_some() || arrow.r#async {
            return None;
        }
        let predicate = Predicate::capture(arrow.get_expression()?, id.name.as_str(), 64)?;
        // A module-level list is filtered once: no variable can pick its members.
        if !predicate.variables().is_empty() {
            return None;
        }
        predicates.push(predicate);
        expr = &member.object;
    }
    Some(List {
        predicates,
        ..List::of(&name, ImportKind::Filter)
    })
}

pub(super) fn collect(
    program: &Program<'_>,
    unsafe_names: &FxHashSet<String>,
) -> FxHashMap<String, List> {
    filtered::consts(program)
        .filter_map(|item| {
            let BindingPattern::BindingIdentifier(id) = &item.id else {
                return None;
            };
            if unsafe_names.contains(id.name.as_str()) {
                return None;
            }
            Some((id.name.to_string(), chain(item.init.as_ref()?)?))
        })
        .collect()
}
