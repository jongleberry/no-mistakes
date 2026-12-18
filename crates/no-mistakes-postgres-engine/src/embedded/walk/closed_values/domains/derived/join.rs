//! `.map(pure).join(literal)` over closed arrays, evaluated as one string.
use super::super::unwrap_ts_wrappers;
use super::{chain, Ctx, Val, Vals};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::derived_arrays::expression_values;
use oxc_ast::ast::{Argument, CallExpression, Expression};

/// `receiver.map(pure).join('sep')` over closed arrays, as one closed string.
/// `shadowed` says a name is rebound where the call runs, so its array is not
/// the module's.
pub(in crate::embedded::walk) fn join_text(
    call: &CallExpression<'_>,
    vals: &Vals,
    source: &str,
    shadowed: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.optional || call.optional || member.property.name != "join" {
        return None;
    }
    let [Argument::StringLiteral(separator)] = call.arguments.as_slice() else {
        return None;
    };
    if chain::chain_root_name(&member.object).is_none_or(shadowed) {
        return None;
    }
    let ctx = Ctx::new(vals, source);
    let values = expression_values(&member.object, &ctx).ok()?;
    if values.len() > 64 {
        return None;
    }
    let parts = values
        .iter()
        .map(|value| match value {
            Val::Str(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let text = parts.join(&js_literal(separator));
    (text.len() <= 4096).then_some(text)
}
