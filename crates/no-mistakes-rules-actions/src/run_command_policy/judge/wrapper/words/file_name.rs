use super::value::{unescape, unescape_quoted};
use crate::script_expressions::interpolated_expression_end;
use tree_sitter::Node;

/// Characters Bash expands in an unquoted word.
const EXPANDED: &[char] = &['*', '?', '[', ']', '{', '}', '(', ')'];

/// The file name of a path whose folder is only known at run time, such as
/// `x.sh` in `"$DIR/x.sh"`. `None` when a variable may be part of the name.
pub(super) fn of(node: Node<'_>, source: &str) -> Option<String> {
    let mut tail = String::new();
    append(node, source, &mut tail);
    let (_, name) = tail.rsplit_once('/')?;
    (!name.is_empty()).then(|| name.to_string())
}

/// Appends what Bash certainly passes on, and empties `tail` at anything else,
/// so `tail` ends up as the text after the last expansion.
fn append(node: Node<'_>, source: &str, tail: &mut String) {
    let text = &source[node.byte_range()];
    let mut cursor = node.walk();
    match node.kind() {
        "command_name" | "concatenation" => {
            for child in node.children(&mut cursor) {
                append(child, source, tail);
            }
        }
        "word" | "number" => {
            let rest = after_expressions(text, tail);
            if rest.contains(EXPANDED) {
                tail.clear();
            } else {
                tail.push_str(&unescape(rest, |_| true));
            }
        }
        "raw_string" => {
            let rest = after_expressions(text, tail);
            tail.push_str(rest.trim_matches('\''));
        }
        "string" => {
            let mut at = node.start_byte() + 1;
            for child in node.named_children(&mut cursor) {
                if child.kind() != "string_content" {
                    tail.clear();
                    at = child.end_byte();
                }
            }
            let rest = after_expressions(&source[at..node.end_byte() - 1], tail);
            tail.push_str(&unescape_quoted(rest));
        }
        _ => tail.clear(),
    }
}

/// `text` after its last `${{ }}`, which GitHub replaces before Bash runs.
fn after_expressions<'a>(mut text: &'a str, tail: &mut String) -> &'a str {
    while let Some(start) = text.find("${{") {
        tail.clear();
        let body = &text[start + 3..];
        let Some(end) = interpolated_expression_end(body) else {
            return "";
        };
        text = &body[end + 2..];
    }
    text
}
