use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression};

use super::launch::is_folder_flag;

/// Extract a string literal or template literal (quasis concatenated) from an argument.
pub(super) fn string_or_template_arg(args: &[Argument], index: usize) -> Option<String> {
    let arg = args.get(index)?;
    let expr = arg.as_expression()?;
    string_or_template_literal(expr)
}

/// Extract a string literal or template literal (quasis concatenated) from an expression.
pub(super) fn string_or_template_literal(expr: &Expression) -> Option<String> {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::StringLiteral(s) => Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned()),
        Expression::TemplateLiteral(tl) => Some(template_literal_text(tl)),
        _ => None,
    }
}

pub(super) fn template_literal_text(tl: &oxc_ast::ast::TemplateLiteral<'_>) -> String {
    let parts: Vec<_> = tl
        .quasis
        .iter()
        .filter_map(|q| {
            q.value
                .cooked
                .map(|_| no_mistakes_ts_facts::ast::template_quasi_text(q))
        })
        .collect();
    parts.join("")
}

/// A template with `$` where each `${…}` stood.
pub(super) fn marked_template(expr: &Expression) -> Option<String> {
    let Expression::TemplateLiteral(tl) = expr else {
        return None;
    };
    let parts = tl
        .quasis
        .iter()
        .map(no_mistakes_ts_facts::ast::template_quasi_text);
    (!tl.expressions.is_empty()).then(|| parts.collect::<Vec<_>>().join("$"))
}

/// A call's command string. A dropped `${…}` stays as `$` when the command
/// changes its folder, so a computed folder is not guessed.
pub(super) fn command_text(expr: &Expression) -> Option<String> {
    let dropped = string_or_template_literal(expr)?;
    let marked = marked_template(unwrap_ts_wrappers(expr)).filter(|marked| {
        marked.split_whitespace().any(|word| {
            is_folder_flag(word.split('=').next().unwrap_or(word))
                || (is_attached_folder(word) && word.contains('$'))
        })
    });
    Some(marked.unwrap_or(dropped))
}

/// `-Cdir`: the folder is part of the flag's own word.
pub(super) fn is_attached_folder(word: &str) -> bool {
    word.len() > 2 && word.starts_with("-C")
}

pub(super) fn literal_string(expr: &Expression) -> Option<String> {
    let expr = unwrap_ts_wrappers(expr);
    if let Expression::StringLiteral(s) = expr {
        Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned())
    } else {
        None
    }
}

/// Attempt to get the short name of a callee (last identifier in a chain).
pub(super) fn callee_name<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(m) => Some(m.property.name.as_str()),
        _ => None,
    }
}
