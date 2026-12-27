use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_semantic::Semantic;

const SYNC_PRIMITIVE_GLOBALS: &[&str] = &[
    "String",
    "Number",
    "Boolean",
    "BigInt",
    "Symbol",
    "atob",
    "btoa",
    "encodeURIComponent",
    "decodeURIComponent",
    "encodeURI",
    "decodeURI",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
];
const SYNC_FORWARDING_GLOBALS: &[&str] = &["structuredClone"];
const SYNC_NUMBER_METHODS: &[&str] = &[
    "isNaN",
    "isFinite",
    "isInteger",
    "isSafeInteger",
    "parseInt",
    "parseFloat",
];
const SYNC_PRIMITIVE_OBJECT_METHODS: &[&str] = &[
    "keys",
    "hasOwn",
    "is",
    "isFrozen",
    "isSealed",
    "isExtensible",
    "getOwnPropertyNames",
    "getOwnPropertySymbols",
];

const SYNC_FORWARDING_OBJECT_METHODS: &[&str] = &[
    "values",
    "entries",
    "fromEntries",
    "freeze",
    "seal",
    "preventExtensions",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
    "getPrototypeOf",
];

const SYNC_DATE_METHODS: &[&str] = &["parse", "UTC", "now"];
const SYNC_STRING_METHODS: &[&str] = &["fromCharCode", "fromCodePoint", "raw"];
const SYNC_URL_METHODS: &[&str] = &["canParse", "parse"];

pub(in crate::test_flow::syntax) fn is_unshadowed_global(
    id: &IdentifierReference<'_>,
    semantic: &Semantic<'_>,
) -> bool {
    let scope = semantic.scoping();
    id.reference_id
        .get()
        .is_some_and(|id| scope.get_reference(id).symbol_id().is_none())
}

fn has_single_non_spread_arg(args: &[Argument<'_>]) -> bool {
    matches!(args, [arg] if !matches!(arg, Argument::SpreadElement(_)))
}

fn is_fresh_object_assign(property: &str, args: &[Argument<'_>]) -> bool {
    property == "assign"
        && matches!(
            args.first()
                .and_then(Argument::as_expression)
                .map(Expression::get_inner_expression),
            Some(Expression::ObjectExpression(_))
        )
}

fn is_safe_json_call(property: &str, args: &[Argument<'_>]) -> bool {
    if matches!(args.first(), Some(Argument::SpreadElement(_))) {
        return false;
    }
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

fn is_forwarding_array_call(property: &str, args: &[Argument<'_>]) -> bool {
    property == "of" || (property == "from" && has_single_non_spread_arg(args))
}

fn is_forwarding_builtin_member(object: &str, property: &str, args: &[Argument<'_>]) -> bool {
    match object {
        "Array" => is_forwarding_array_call(property, args),
        "Object" => {
            SYNC_FORWARDING_OBJECT_METHODS.contains(&property)
                || is_fresh_object_assign(property, args)
        }
        _ => false,
    }
}

fn is_primitive_builtin_member(object: &str, property: &str, args: &[Argument<'_>]) -> bool {
    match object {
        "JSON" => is_safe_json_call(property, args),
        "Math" => true,
        "Number" => SYNC_NUMBER_METHODS.contains(&property),
        "Array" => property == "isArray",
        "Object" => SYNC_PRIMITIVE_OBJECT_METHODS.contains(&property),
        "Date" => SYNC_DATE_METHODS.contains(&property),
        "String" => SYNC_STRING_METHODS.contains(&property),
        "URL" => SYNC_URL_METHODS.contains(&property),
        _ => false,
    }
}

fn matches_unshadowed_call(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
    globals: &[&str],
    member_pred: fn(&str, &str, &[Argument<'_>]) -> bool,
) -> bool {
    matches!(
        call.callee.get_inner_expression(),
        Expression::Identifier(id)
            if globals.contains(&id.name.as_str()) && is_unshadowed_global(id, semantic)
    ) || matches!(
        call.callee.get_inner_expression(),
        Expression::StaticMemberExpression(member)
            if !member.optional
                && matches!(
                    member.object.get_inner_expression(),
                    Expression::Identifier(id)
                        if is_unshadowed_global(id, semantic)
                            && member_pred(
                                id.name.as_str(),
                                member.property.name.as_str(),
                                &call.arguments,
                            )
                )
    )
}

pub(in crate::test_flow) fn console_method<'a>(
    call: &'a CallExpression<'_>,
    semantic: &Semantic<'_>,
) -> Option<&'a str> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    (!member.optional
        && matches!(
            member.object.get_inner_expression(),
            Expression::Identifier(id) if id.name == "console" && is_unshadowed_global(id, semantic)
        ))
    .then_some(member.property.name.as_str())
}

pub(in crate::test_flow) fn forwards_handle_call(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
) -> bool {
    matches_unshadowed_call(
        call,
        semantic,
        SYNC_FORWARDING_GLOBALS,
        is_forwarding_builtin_member,
    )
}

pub(super) fn is_sync_builtin_global_expr(expr: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    matches!(
        expr.get_inner_expression(),
        Expression::Identifier(id)
            if (SYNC_PRIMITIVE_GLOBALS.contains(&id.name.as_str())
                || SYNC_FORWARDING_GLOBALS.contains(&id.name.as_str()))
                && is_unshadowed_global(id, semantic)
    )
}

pub(in crate::test_flow) fn is_sync_builtin_call(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
) -> bool {
    forwards_handle_call(call, semantic)
        || matches_unshadowed_call(
            call,
            semantic,
            SYNC_PRIMITIVE_GLOBALS,
            is_primitive_builtin_member,
        )
}
