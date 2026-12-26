use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_semantic::Semantic;

const SYNC_BUILTIN_GLOBALS: &[&str] = &[
    "String",
    "Number",
    "Boolean",
    "BigInt",
    "encodeURIComponent",
    "decodeURIComponent",
    "encodeURI",
    "decodeURI",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
];

fn is_unshadowed_global(id: &IdentifierReference<'_>, semantic: &Semantic<'_>) -> bool {
    id.reference_id.get().is_some_and(|ref_id| {
        semantic
            .scoping()
            .get_reference(ref_id)
            .symbol_id()
            .is_none()
    })
}

fn is_safe_json_call(property: &str, args: &[Argument<'_>]) -> bool {
    (property == "stringify"
        && (args.len() == 1
            || matches!(
                args.get(1)
                    .and_then(Argument::as_expression)
                    .map(Expression::get_inner_expression),
                Some(Expression::NullLiteral(_))
            )))
        || (property == "parse" && args.len() == 1)
}

fn is_sync_builtin_member(object: &str, property: &str, args: &[Argument<'_>]) -> bool {
    match object {
        "JSON" => is_safe_json_call(property, args),
        "Math" => true,
        "Number" => matches!(
            property,
            "isNaN" | "isFinite" | "isInteger" | "isSafeInteger" | "parseInt" | "parseFloat"
        ),
        "Array" => property == "isArray",
        _ => false,
    }
}

pub(super) fn is_console_call(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> bool {
    matches!(
        call.callee.get_inner_expression(),
        Expression::StaticMemberExpression(member)
            if !member.optional
                && matches!(
                    member.object.get_inner_expression(),
                    Expression::Identifier(id)
                        if id.name == "console" && is_unshadowed_global(id, semantic)
                )
    )
}

pub(super) fn is_sync_builtin_call(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> bool {
    matches!(
        call.callee.get_inner_expression(),
        Expression::Identifier(id)
            if SYNC_BUILTIN_GLOBALS.contains(&id.name.as_str())
                && is_unshadowed_global(id, semantic)
    ) || matches!(
        call.callee.get_inner_expression(),
        Expression::StaticMemberExpression(member)
            if !member.optional
                && matches!(
                    member.object.get_inner_expression(),
                    Expression::Identifier(id)
                        if is_unshadowed_global(id, semantic)
                            && is_sync_builtin_member(
                                id.name.as_str(),
                                member.property.name.as_str(),
                                &call.arguments,
                            )
                )
    )
}
