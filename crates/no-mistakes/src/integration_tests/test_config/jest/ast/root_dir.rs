//! Reading the `rootDir` value expression: literals, the folder of the config file in
//! both module systems, and the `path.join`/`path.resolve` forms configs use.

use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{CallExpression, Expression};
use std::collections::BTreeMap;
use std::path::Path;

type Bindings<'n, 'a> = &'n BTreeMap<String, &'a Expression<'a>>;

/// The literal of one `rootDir` value after `const` aliases are resolved, as the test
/// planner reads it. The folder of the config, also in `path.join` and `path.resolve` with
/// literal segments, is that of `path`, the file that writes it: a base config can be in
/// another folder than the config that spreads it.
pub(in crate::integration_tests::test_config) fn evaluate<'a>(
    value: &'a Expression<'a>,
    bindings: Bindings<'_, 'a>,
    source: &str,
    path: &Path,
) -> Option<String> {
    let value = resolved(value, bindings);
    let from_folder = |relative: String| {
        let folder = path.parent().unwrap_or(path);
        super::super::mapper::slash_path(&normalize_path(&folder.join(relative)))
    };
    if is_config_folder(value, bindings) {
        return Some(from_folder(".".to_string()));
    }
    if let Expression::CallExpression(call) = value {
        if matches!(callee_name(&call.callee)?, "join" | "resolve") {
            return evaluate_join(call, bindings).map(from_folder);
        }
    }
    shared::optional_string(value, source)
}

/// A setup file that is written relative to the config file: `require.resolve("./setup.js")`
/// or `path.join(__dirname, "setup.js")`.
pub(in crate::integration_tests::test_config) fn evaluate_file<'a>(
    value: &'a Expression<'a>,
    bindings: Bindings<'_, 'a>,
) -> Option<String> {
    let Expression::CallExpression(call) = value else {
        return None;
    };
    if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
        if member.object.is_specific_id("require") && member.property.name == "resolve" {
            let Expression::StringLiteral(file) = only_argument(call, bindings)? else {
                return None;
            };
            return file.value.as_str().map(str::to_string);
        }
    }
    matches!(callee_name(&call.callee)?, "join" | "resolve")
        .then(|| evaluate_join(call, bindings))
        .flatten()
}

fn resolved<'a>(value: &'a Expression<'a>, bindings: Bindings<'_, 'a>) -> &'a Expression<'a> {
    unwrap_ts_wrappers(shared::expression_value(value, bindings))
}

/// The property or bare name of the callee: `path.join` and a destructured
/// `join` both read as `join`.
fn callee_name<'a>(callee: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    }
}

/// `join(__dirname, <literals>)` or `resolve(__dirname, <literals>)`: every
/// segment after the folder must be a plain string, and none absolute.
fn evaluate_join<'a>(call: &'a CallExpression<'a>, bindings: Bindings<'_, 'a>) -> Option<String> {
    let mut arguments = call.arguments.iter();
    let first = arguments.next()?.as_expression()?;
    if !is_config_folder(resolved(first, bindings), bindings) {
        return None;
    }
    literal_segments(arguments)
}

pub(super) fn literal_segments<'a, 'b>(
    arguments: impl Iterator<Item = &'b oxc_ast::ast::Argument<'a>>,
) -> Option<String>
where
    'a: 'b,
{
    let mut segments = Vec::new();
    for argument in arguments {
        let expression = unwrap_ts_wrappers(argument.as_expression()?);
        let Expression::StringLiteral(literal) = expression else {
            return None;
        };
        let segment = literal.value.as_str()?;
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

/// The folder of the config file: the CommonJS `__dirname`, `import.meta.dirname`, or
/// `dirname` of the config file. A `__dirname` that the file declares is resolved before.
fn is_config_folder<'a>(value: &'a Expression<'a>, bindings: Bindings<'_, 'a>) -> bool {
    match value {
        Expression::Identifier(id) => id.name == "__dirname",
        Expression::CallExpression(call) => {
            let argument = only_argument(call, bindings);
            match callee_name(&call.callee) {
                Some("dirname") => argument.is_some_and(|file| is_config_file(file, bindings)),
                Some("fileURLToPath") => argument.is_some_and(is_config_folder_url),
                _ => false,
            }
        }
        _ => is_import_meta(value, "dirname"),
    }
}

/// The CommonJS `__filename`, `import.meta.filename` or `fileURLToPath(import.meta.url)`.
fn is_config_file<'a>(value: &'a Expression<'a>, bindings: Bindings<'_, 'a>) -> bool {
    match value {
        Expression::Identifier(id) => id.name == "__filename",
        Expression::CallExpression(call) => {
            callee_name(&call.callee) == Some("fileURLToPath")
                && only_argument(call, bindings).is_some_and(|url| is_import_meta(url, "url"))
        }
        _ => is_import_meta(value, "filename"),
    }
}

/// `new URL(".", import.meta.url)`.
fn is_config_folder_url(value: &Expression<'_>) -> bool {
    let Expression::NewExpression(url) = value else {
        return false;
    };
    let [path, base] = url.arguments.as_slice() else {
        return false;
    };
    let is_folder = matches!(
        path.as_expression(),
        Some(Expression::StringLiteral(path)) if path.value == "." || path.value == "./"
    );
    is_folder
        && url.callee.is_specific_id("URL")
        && base
            .as_expression()
            .is_some_and(|base| is_import_meta(base, "url"))
}

fn only_argument<'a>(
    call: &'a CallExpression<'a>,
    bindings: Bindings<'_, 'a>,
) -> Option<&'a Expression<'a>> {
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    Some(resolved(argument.as_expression()?, bindings))
}

fn is_import_meta(value: &Expression<'_>, name: &str) -> bool {
    let Expression::StaticMemberExpression(member) = value else {
        return false;
    };
    member.property.name == name
        && matches!(
            unwrap_ts_wrappers(&member.object),
            Expression::ImportMeta(_)
        )
}
