use super::{
    deferred::List, filtered, imported::ImportKind, unwrap_ts_wrappers, BindingPattern, Expression,
    Program,
};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::BinaryOperator;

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
        let Expression::BinaryExpression(b) = unwrap_ts_wrappers(arrow.get_expression()?) else {
            return None;
        };
        let Expression::Identifier(left) = unwrap_ts_wrappers(&b.left) else {
            return None;
        };
        let Expression::StringLiteral(right) = unwrap_ts_wrappers(&b.right) else {
            return None;
        };
        if left.name != id.name {
            return None;
        }
        let include = match b.operator {
            BinaryOperator::StrictEquality => true,
            BinaryOperator::StrictInequality => false,
            _ => return None,
        };
        predicates.push((right.value.as_str()?.to_owned(), include));
        expr = &member.object;
    }
    Some(List {
        name,
        kind: ImportKind::Filter,
        guards: Vec::new(),
        predicates,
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
