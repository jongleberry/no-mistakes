//! `tree-sitter-bash` bounds for closed subshells and individual commands.

mod blank;

use crate::docker_build_secrets::secret_expr::mask_github_expressions;
pub use blank::Collapsed;
use blank::{blank_in_tree, unescape_double};
use std::borrow::Cow;
use tree_sitter::{Node, Parser};

fn parse_masked(source: &str) -> Option<tree_sitter::Tree> {
    let masked = mask_github_expressions(source)?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    parser.parse(&masked, None)
}

/// Blanks closed subshells, substitutions (leaving a `$` marker), and
/// heredoc bodies before `before_byte`, descending into enclosing quoted
/// scripts such as `bash -c "cd apps && ..."`.
pub fn visible_prefixes(source: &str, before_byte: usize) -> Vec<String> {
    let mut out = Vec::new();
    collect_prefixes(source, before_byte.min(source.len()), 0, &mut out);
    out
}

fn collect_prefixes(source: &str, limit: usize, depth: usize, out: &mut Vec<String>) {
    if limit == 0 {
        return;
    }
    let Some(tree) = parse_masked(source).filter(|_| depth < 8) else {
        out.push(source[..limit].to_owned());
        return;
    };
    if let Some(node) = enclosing_quote(tree.root_node(), limit) {
        if let Some((inner, rel)) = quote_inner(source, node, limit, true) {
            out.push(blank_in_tree(source, &tree, node.start_byte()));
            collect_prefixes(&inner, rel, depth + 1, out);
            return;
        }
    }
    out.push(blank_in_tree(source, &tree, limit));
}

fn enclosing_quote(node: Node<'_>, at: usize) -> Option<Node<'_>> {
    if node.start_byte() > at || node.end_byte() <= at {
        return None;
    }
    if matches!(node.kind(), "raw_string" | "string") && !node.has_error() {
        return Some(node);
    }
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find_map(|child| enclosing_quote(child, at));
    found
}

fn quote_inner<'a>(
    source: &'a str,
    node: Node<'_>,
    offset: usize,
    allow_end: bool,
) -> Option<(Cow<'a, str>, usize)> {
    let quote = if node.kind() == "raw_string" {
        '\''
    } else {
        '"'
    };
    let inner_start = node.start_byte() + 1;
    let raw = &source[node.byte_range()];
    let inner_end = node.end_byte() - usize::from(raw.len() > 1 && raw.ends_with(quote));
    let rel = offset.checked_sub(inner_start)?;
    let inside = if allow_end {
        inner_start + rel <= inner_end
    } else {
        inner_start + rel < inner_end
    };
    if !inside {
        return None;
    }
    let inner = &source[inner_start..inner_end];
    if quote == '\'' {
        Some((Cow::Borrowed(inner), rel))
    } else {
        let (unescaped, mapped) = unescape_double(inner, rel);
        Some((Cow::Owned(unescaped), mapped))
    }
}

/// The command text starting at `command_start`, bounded before the delimiter
/// closing any enclosing subshell, substitution, backtick, or quoted script.
pub fn command_slice(source: &str, command_start: usize) -> Cow<'_, str> {
    slice_at(source, command_start.min(source.len()), 0)
}

fn slice_at(source: &str, command_start: usize, depth: usize) -> Cow<'_, str> {
    if depth >= 8 || command_start >= source.len() {
        return Cow::Borrowed(source.get(command_start..).unwrap_or(""));
    }
    let Some(tree) = parse_masked(source) else {
        return line_fallback(source, command_start);
    };
    let Some(node) = deepest_enclosing(tree.root_node(), command_start) else {
        return line_fallback(source, command_start);
    };
    match node.kind() {
        "command" => {
            let end = node
                .parent()
                .filter(|parent| {
                    parent.kind() == "redirected_statement"
                        && parent.child_by_field_name("body") == Some(node)
                        && !parent.has_error()
                })
                .map_or(node.end_byte(), |parent| parent.end_byte());
            Cow::Borrowed(&source[command_start..end.min(source.len())])
        }
        "raw_string" | "string" => {
            let Some((inner, mapped)) = quote_inner(source, node, command_start, false) else {
                return line_fallback(source, command_start);
            };
            if mapped >= inner.len() {
                return Cow::Owned(String::new());
            }
            Cow::Owned(slice_at(&inner, mapped, depth + 1).into_owned())
        }
        _ => line_fallback(source, command_start),
    }
}

fn deepest_enclosing(node: Node<'_>, at: usize) -> Option<Node<'_>> {
    if node.start_byte() > at || node.end_byte() <= at {
        return None;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if let Some(found) = deepest_enclosing(child, at) {
            return Some(found);
        }
    }
    (matches!(node.kind(), "command" | "raw_string" | "string") && !node.has_error())
        .then_some(node)
}

/// Replaces each closed `$(...)`, backtick, or `$(( ... ))` expansion in
/// `command` with an indexed dynamic placeholder so spaces or operators inside
/// it do not split the surrounding command. [`Collapsed::restore`] maps
/// placeholders back to the written text.
pub fn collapse_substitutions(command: &str) -> Collapsed<'_> {
    if (!command.contains("$(") && !command.contains('`')) || command.contains('\x00') {
        return Collapsed::borrowed(command);
    }
    let Some(tree) = parse_masked(command) else {
        return Collapsed::borrowed(command);
    };
    blank::collapse_substitutions_in_tree(command, &tree)
}

fn line_fallback(source: &str, start: usize) -> Cow<'_, str> {
    let tail = source.get(start..).unwrap_or("");
    let end = tail.find('\n').unwrap_or(tail.len());
    Cow::Borrowed(&tail[..end])
}
