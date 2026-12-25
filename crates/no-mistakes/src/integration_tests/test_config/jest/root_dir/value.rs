//! Reading the `rootDir` value expression: literals, `__dirname` in both
//! module systems, and the `path.join`/`path.resolve` forms configs use.

use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{CallExpression, Expression};

/// The literal of one `rootDir` value after `const` aliases are resolved, as
/// the test planner reads it. `__dirname` is the config file's own folder in
/// either module system: the CommonJS global, or the ESM
/// `dirname(fileURLToPath(import.meta.url))` definition. `path.join` and
/// `path.resolve` over that folder with literal segments read as the joined
/// relative path.
pub(crate) fn evaluate_root_dir_value(value: &Expression<'_>, source: &str) -> Option<String> {
    let value = unwrap_ts_wrappers(value);
    if matches!(value, Expression::Identifier(id) if id.name == "__dirname") {
        return Some(".".to_string());
    }
    if let Expression::CallExpression(call) = value {
        if let Some(joined) = evaluate_path_call(call) {
            return Some(joined);
        }
    }
    shared::optional_string(value, source)
}

fn evaluate_path_call(call: &CallExpression<'_>) -> Option<String> {
    let name = callee_name(&call.callee)?;
    match name.as_str() {
        "join" | "resolve" => evaluate_join(call),
        "dirname" => evaluate_esm_dirname(call),
        _ => None,
    }
}

/// The property or bare name of the callee: `path.join` and a destructured
/// `join` both read as `join`.
fn callee_name(callee: &Expression<'_>) -> Option<String> {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(identifier) => Some(identifier.name.to_string()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.to_string()),
        _ => None,
    }
}

/// `join(__dirname, <literals>)` or `resolve(__dirname, <literals>)`: every
/// segment after the folder must be a plain string, and none absolute.
fn evaluate_join(call: &CallExpression<'_>) -> Option<String> {
    let mut arguments = call.arguments.iter();
    let first = arguments.next()?.as_expression()?;
    if !is_dirname_value(unwrap_ts_wrappers(first)) {
        return None;
    }
    let mut segments = Vec::new();
    for argument in arguments {
        let expression = unwrap_ts_wrappers(argument.as_expression()?);
        let Expression::StringLiteral(literal) = expression else {
            return None;
        };
        let Some(segment) = literal.value.as_str() else {
            return None;
        };
        if segment.starts_with('/') {
            return None;
        }
        segments.push(segment.to_string());
    }
    if segments.is_empty() {
        return Some(".".to_string());
    }
    Some(format!("./{}", segments.join("/")))
}

/// `dirname(fileURLToPath(import.meta.url))` is the ESM `__dirname`.
fn evaluate_esm_dirname(call: &CallExpression<'_>) -> Option<String> {
    let argument = call.arguments.first()?.as_expression()?;
    let Expression::CallExpression(inner) = unwrap_ts_wrappers(argument) else {
        return None;
    };
    (callee_name(&inner.callee).as_deref() == Some("fileURLToPath")
        && inner.arguments.len() == 1
        && inner
            .arguments
            .first()
            .and_then(|argument| argument.as_expression())
            .is_some_and(|argument| is_import_meta_url(unwrap_ts_wrappers(argument))))
    .then(|| ".".to_string())
}

fn is_import_meta_url(expression: &Expression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = expression else {
        return false;
    };
    member.property.name == "url"
        && matches!(
            unwrap_ts_wrappers(&member.object),
            Expression::ImportMeta(_)
        )
}

/// The folder of the config file: the CommonJS `__dirname` global or the ESM
/// `dirname(fileURLToPath(import.meta.url))` definition.
fn is_dirname_value(value: &Expression<'_>) -> bool {
    if matches!(value, Expression::Identifier(id) if id.name == "__dirname") {
        return true;
    }
    matches!(
        value,
        Expression::CallExpression(call)
            if callee_name(&call.callee).as_deref() == Some("dirname")
                && evaluate_esm_dirname(call).is_some()
    )
}
