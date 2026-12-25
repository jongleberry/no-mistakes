//! What the called function of a call says by its name.
use oxc_ast::ast::{CallExpression, Expression};

/// `memo`, `React.memo`: the calls that component facts already read.
pub(super) fn is_react_wrapper(callee: &Expression<'_>) -> bool {
    matches!(
        react_name(callee),
        Some("memo" | "forwardRef" | "lazy" | "dynamic")
    )
}

pub(super) fn react_name<'e>(callee: &'e Expression<'_>) -> Option<&'e str> {
    match callee {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(member) if matches!(&member.object, Expression::Identifier(it) if it.name == "React") => {
            Some(member.property.name.as_str())
        }
        _ => None,
    }
}

/// `fields.map((field) => <th />)`, `Array.from(…, () => <Row />)`: the value is
/// an array, and the callback is no component of its own.
pub(super) fn is_list(call: &CallExpression<'_>) -> bool {
    let callee = call.callee.get_inner_expression();
    callee.is_specific_member_access("Array", "from")
        || matches!(callee, Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "map" | "flatMap"))
}

/// The called function as written, for messages.
pub(super) fn written(callee: &Expression<'_>) -> String {
    match callee {
        Expression::Identifier(id) => id.name.to_string(),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) => format!("{}.{}", object.name, member.property.name),
            _ => member.property.name.to_string(),
        },
        _ => "a call".to_string(),
    }
}
