use super::super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// Follow only result-producing paths: a helper used as a condition does not
/// make the chosen result an alias of that helper's mutable builder.
pub(super) fn contains(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
    let mut pending = vec![expr];
    while let Some(expr) = pending.pop() {
        match unwrap_ts_wrappers(expr) {
            Expression::ConditionalExpression(branch) => {
                pending.extend([&branch.consequent, &branch.alternate]);
            }
            Expression::LogicalExpression(branch) => {
                pending.extend([&branch.left, &branch.right]);
            }
            Expression::CallExpression(call) => {
                if super::super::resolve::compose::contains_parameter_helper(expr, visitor) {
                    return true;
                }
                if let Expression::ComputedMemberExpression(member) =
                    unwrap_ts_wrappers(&call.callee)
                {
                    if matches!(unwrap_ts_wrappers(&member.expression), Expression::StringLiteral(property) if property.value == "append")
                    {
                        pending.push(&member.object);
                    }
                }
            }
            _ => {}
        }
    }
    false
}

/// A direct local builder result has its aliases tracked by
/// refresh_builder_identity. Subsequent mutations invalidate the stored forms.
pub(super) fn tracked_result<'a>(visitor: &ScopeVisitor<'_>, mut expr: &'a Expression<'a>) -> bool {
    while let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) {
        if let Some(base) = super::template::append::receiver(call) {
            expr = base;
            continue;
        }
        let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
            return false;
        };
        let name = id.name.as_str();
        if visitor.shadowed_locally(name) || visitor.bindings.contains(name) {
            return false;
        }
        if let Some(builder) = visitor.functions.parameter_builder(name) {
            return builder.has_guards();
        }
        return visitor.is_hole_helper(name)
            && super::super::imported::passes_builder(visitor, call);
    }
    false
}
