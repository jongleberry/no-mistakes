use super::{plain_word, Parse, Walker};
use tree_sitter::Node;

/// Directory tracking needs the compound boundaries that ordinary command
/// consumers discard. Keep them in source order alongside the decoded calls.
pub(crate) fn scoped_commands(script: &str, root: Node<'_>) -> Option<Parse> {
    if root.has_error() {
        return None;
    }
    let mut walker = Walker::new(script, true, false);
    walker.scoped = true;
    walker.walk(root, false, false);
    for command in &mut walker.commands {
        // Only the closing boundary hands a compound's output to the next stage.
        if command
            .words
            .first()
            .is_some_and(|word| matches!(word.text.as_str(), "case" | "for" | "select"))
        {
            command.pipes_to_next = false;
            command.pipeline = false;
        }
        for word in &mut command.words {
            word.quotes.decode_argument(&mut word.text);
        }
    }
    walker.finish()
}

// Use the same pipeline position as executable calls, including the
// pipeline attached to a here-document redirect by tree-sitter-bash.
pub(super) fn boundaries(walker: &mut Walker<'_>, node: Node<'_>, pipeline: bool, outgoing: bool) {
    match node.kind() {
        "command" if split_argument(node) => walker.unsupported = true,
        "compound_statement" if walker.script[node.byte_range()].starts_with("((") => {
            walker.push_command(node, Vec::new(), false, pipeline, outgoing);
        }
        "while_statement" | "for_statement" | "c_style_for_statement" => {
            markers(walker, node, outgoing);
            if let Some(body) = node.child_by_field_name("body") {
                markers(walker, body, outgoing);
            }
        }
        "if_statement" | "compound_statement" | "case_statement" | "subshell" => {
            markers(walker, node, outgoing);
        }
        _ => {}
    }
}

fn markers(walker: &mut Walker<'_>, node: Node<'_>, outgoing: bool) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        // for and case already have a header command. A subshell opening
        // also anchors the group before the first command's leading spaces.
        if !matches!(
            child.kind(),
            "if" | "while" | "until" | "fi" | "done" | "esac" | "{" | "}" | "(" | ")"
        ) {
            continue;
        }
        let mut word = plain_word(walker.script, child);
        word.header = true;
        let closing = matches!(child.kind(), "fi" | "done" | "esac" | "}" | ")");
        let pipes = closing && outgoing;
        walker.push_command(child, vec![word], false, false, pipes);
    }
}

fn split_argument(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let mut end = node.child_by_field_name("name").map(|n| n.end_byte());
    for argument in node.children_by_field_name("argument", &mut cursor) {
        if end == Some(argument.start_byte()) {
            return true;
        }
        end = Some(argument.end_byte());
    }
    false
}
