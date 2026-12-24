pub(crate) use crate::shell_escapes::{push_ansi_c, push_double_quoted, push_unquoted};
use tree_sitter::{Node, Parser, Tree};

pub(super) fn strip_comments(script: &str) -> Vec<&str> {
    let Some(tree) = parse(script) else {
        return script.lines().collect();
    };
    let comments = comment_starts(tree.root_node());
    let mut offset = 0;
    let mut out = Vec::new();
    for raw in script.split('\n') {
        let start = offset;
        offset += raw.len() + 1;
        if start == script.len() {
            break;
        }
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let end = start + line.len();
        let next = comments.partition_point(|pos| *pos < start);
        if let Some(&pos) = comments.get(next).filter(|pos| **pos < end) {
            out.push(line[..pos - start].trim_end());
        } else {
            out.push(line);
        }
    }
    out
}

pub(super) fn mentions_path(script: &str, target: &str) -> bool {
    let Some(tree) = parse(script) else {
        return false;
    };
    let mut pending = vec![(tree.root_node(), false)];
    while let Some((node, in_word)) = pending.pop() {
        let kind = node.kind();
        if kind == "comment" {
            continue;
        }
        if !in_word && is_word_node(kind) {
            let mut decoded = String::new();
            decode_word(script, node, &mut decoded);
            if matches_path_word(&decoded, target) {
                return true;
            }
            if matches!(kind, "concatenation" | "string") {
                push_children(node, true, &mut pending);
            }
            continue;
        }
        let child_in_word =
            in_word && !matches!(kind, "command_substitution" | "process_substitution");
        push_children(node, child_in_word, &mut pending);
    }
    false
}

/// One word after a command name, as the script writes it but without the
/// quotes around the whole word.
pub(super) struct Argument<'a> {
    pub(super) text: &'a str,
    /// Single quotes keep `$` as text.
    pub(super) literal: bool,
}

/// The name and the arguments of the command that `script` starts with.
pub(super) fn leading_command(script: &str) -> Option<(&str, Vec<Argument<'_>>)> {
    let tree = parse(script)?;
    let mut node = tree.root_node();
    while node.kind() != "command" {
        node = node.named_child(0)?;
    }
    let name = node.child_by_field_name("name")?;
    let mut cursor = node.walk();
    let arguments = node
        .children_by_field_name("argument", &mut cursor)
        .map(|argument| {
            let text = &script[argument.byte_range()];
            let quote = match argument.kind() {
                "raw_string" => '\'',
                "string" => '"',
                _ => {
                    return Argument {
                        text,
                        literal: false,
                    }
                }
            };
            let text = text.strip_prefix(quote).unwrap_or(text);
            Argument {
                text: text.strip_suffix(quote).unwrap_or(text),
                literal: quote == '\'',
            }
        })
        .collect();
    Some((&script[name.byte_range()], arguments))
}

fn parse(script: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    parser.parse(script, None)
}

fn comment_starts(root: Node<'_>) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind() == "comment" {
            starts.push(node.start_byte());
            continue;
        }
        let mut cursor = node.walk();
        let start = pending.len();
        pending.extend(node.children(&mut cursor));
        pending[start..].reverse();
    }
    starts
}

fn push_children<'a>(node: Node<'a>, in_word: bool, pending: &mut Vec<(Node<'a>, bool)>) {
    let mut cursor = node.walk();
    let start = pending.len();
    pending.extend(
        node.named_children(&mut cursor)
            .map(|child| (child, in_word)),
    );
    pending[start..].reverse();
}

fn is_word_node(kind: &str) -> bool {
    matches!(
        kind,
        "concatenation" | "word" | "string" | "raw_string" | "ansi_c_string"
    )
}

fn decode_word(script: &str, node: Node<'_>, out: &mut String) {
    match node.kind() {
        "word" => push_unquoted(&script[node.byte_range()], out),
        "raw_string" => {
            let raw = &script[node.byte_range()];
            let inner = raw
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
                .unwrap_or(raw);
            out.push_str(inner);
        }
        "ansi_c_string" => push_ansi_c(&script[node.byte_range()], out),
        "string" => decode_double_quoted(script, node, out),
        "concatenation" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                decode_word(script, child, out);
            }
        }
        _ => out.push_str(&script[node.byte_range()]),
    }
}

fn decode_double_quoted(script: &str, node: Node<'_>, out: &mut String) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "string_content" {
            push_double_quoted(&script[child.byte_range()], out);
        } else {
            out.push_str(&script[child.byte_range()]);
        }
    }
}

fn matches_path_word(decoded: &str, target: &str) -> bool {
    let mut path = decoded;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    let path = path.trim_end_matches('/');
    path == target
        || path
            .strip_suffix(target)
            .is_some_and(|prefix| prefix.ends_with('/'))
}

#[cfg(test)]
mod tests;
