use super::{classify_literal, extend, PathKind};
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn eval_expr(
    expr: Node<'_>,
    source: &str,
    dirs: &[&str],
    helpers: &HashMap<String, PathKind>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    let text = source.get(expr.byte_range()).unwrap_or("").trim();
    if matches!(
        text,
        "FileManager.default" | "FileManager()" | "Foundation.FileManager.default"
    ) {
        return PathKind::FileManager;
    }
    match expr.kind() {
        "line_string_literal" if expr.child_by_field_name("interpolation").is_none() => {
            classify_literal(text.trim_matches('"'), dirs)
        }
        "simple_identifier" => locals.get(text).copied().unwrap_or(PathKind::Unresolved),
        "navigation_expression" => {
            if text.ends_with(".currentDirectoryPath") {
                PathKind::Root("currentDirectoryPath", 0)
            } else if text.ends_with(".temporaryDirectory") {
                PathKind::Root("temporaryDirectory", 0)
            } else if let Some(base) = expr.named_child(0) {
                if text.ends_with(".path") {
                    return eval_expr(base, source, dirs, helpers, locals);
                }
                PathKind::Unresolved
            } else {
                PathKind::Unresolved
            }
        }
        "call_expression" => eval_call(expr, text, source, dirs, helpers, locals),
        _ => PathKind::Unresolved,
    }
}

fn eval_call(
    expr: Node<'_>,
    text: &str,
    source: &str,
    dirs: &[&str],
    helpers: &HashMap<String, PathKind>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    if text.starts_with("NSTemporaryDirectory(") {
        return PathKind::Root("NSTemporaryDirectory", 0);
    }
    if text.contains(".appendingPathComponent(") {
        if let Some(callee) = expr.named_child(0) {
            if let Some(recv) = callee.named_child(0) {
                let base = eval_expr(recv, source, dirs, helpers, locals);
                if let Some(arg) = first_arg_value(expr) {
                    let arg_text = source.get(arg.byte_range()).unwrap_or("").trim();
                    if arg_text.contains("UUID().uuidString")
                        && matches!(
                            base,
                            PathKind::Root("temporaryDirectory" | "NSTemporaryDirectory", 0)
                        )
                    {
                        return PathKind::OwnedTemp(0);
                    }
                    if arg.kind() == "line_string_literal"
                        && arg.child_by_field_name("interpolation").is_none()
                    {
                        return extend(base, arg_text.trim_matches('"'), dirs);
                    }
                }
            }
        }
        return PathKind::Unresolved;
    }
    if let Some(callee) = expr.named_child(0) {
        if callee.kind() == "simple_identifier" {
            let name = source.get(callee.byte_range()).unwrap_or("").trim();
            return helpers.get(name).copied().unwrap_or(PathKind::Unresolved);
        }
    }
    PathKind::Unresolved
}

pub(super) fn first_arg_value(node: Node<'_>) -> Option<Node<'_>> {
    let suffix = node
        .named_children(&mut node.walk())
        .find(|n| n.kind() == "call_suffix")?;
    let args = suffix
        .named_children(&mut suffix.walk())
        .find(|n| n.kind() == "value_arguments")?;
    let first = args
        .named_children(&mut args.walk())
        .find(|n| n.kind() == "value_argument")?;
    first
        .child_by_field_name("value")
        .or_else(|| first.named_children(&mut first.walk()).last())
}

pub(super) fn parameter_bindings(node: Node<'_>, source: &str) -> HashMap<String, PathKind> {
    let mut inner = HashMap::new();
    for param in node
        .named_children(&mut node.walk())
        .filter(|n| n.kind() == "parameter")
    {
        let mut name = None;
        for child in param.named_children(&mut param.walk()) {
            let text = &source[child.byte_range()];
            if child.kind() == "simple_identifier" {
                name = Some(text);
            }
            if child.kind() == "user_type"
                && matches!(text, "FileManager" | "Foundation.FileManager")
            {
                if let Some(name) = name {
                    inner.insert(name.to_owned(), PathKind::FileManager);
                }
            }
        }
    }
    inner
}
