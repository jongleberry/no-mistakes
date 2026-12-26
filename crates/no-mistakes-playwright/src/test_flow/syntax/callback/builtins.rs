use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_semantic::Semantic;

const SYNC_BUILTIN_GLOBALS: &[&str] = &[
    "String",
    "Number",
    "Boolean",
    "BigInt",
    "Symbol",
    "structuredClone",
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

const SYNC_NUMBER_METHODS: &[&str] = &[
    "isNaN",
    "isFinite",
    "isInteger",
    "isSafeInteger",
    "parseInt",
    "parseFloat",
];

const SYNC_OBJECT_METHODS: &[&str] = &[
    "keys",
    "values",
    "entries",
    "fromEntries",
    "assign",
    "hasOwn",
    "is",
    "freeze",
    "seal",
    "preventExtensions",
    "isFrozen",
    "isSealed",
    "isExtensible",
    "getOwnPropertyNames",
    "getOwnPropertySymbols",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
    "getPrototypeOf",
];

const SYNC_DATE_METHODS: &[&str] = &["parse", "UTC", "now"];
const SYNC_STRING_METHODS: &[&str] = &["fromCharCode", "fromCodePoint", "raw"];
const SYNC_URL_METHODS: &[&str] = &["canParse", "parse"];

fn is_unshadowed_global(id: &IdentifierReference<'_>, semantic: &Semantic<'_>) -> bool {
    id.reference_id.get().is_some_and(|ref_id| {
        semantic
            .scoping()
            .get_reference(ref_id)
            .symbol_id()
            .is_none()
    })
}

fn has_single_non_spread_arg(args: &[Argument<'_>]) -> bool {
    matches!(args, [arg] if !matches!(arg, Argument::SpreadElement(_)))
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

fn is_safe_array_call(property: &str, args: &[Argument<'_>]) -> bool {
    matches!(property, "isArray" | "of") || (property == "from" && has_single_non_spread_arg(args))
}

fn is_sync_builtin_member(object: &str, property: &str, args: &[Argument<'_>]) -> bool {
    match object {
        "JSON" => is_safe_json_call(property, args),
        "Math" => true,
        "Number" => SYNC_NUMBER_METHODS.contains(&property),
        "Array" => is_safe_array_call(property, args),
        "Object" => SYNC_OBJECT_METHODS.contains(&property),
        "Date" => SYNC_DATE_METHODS.contains(&property),
        "String" => SYNC_STRING_METHODS.contains(&property),
        "URL" => SYNC_URL_METHODS.contains(&property),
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
