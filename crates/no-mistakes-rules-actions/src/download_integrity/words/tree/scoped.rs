use super::{plain_word, Parse, Walker};
use tree_sitter::Node;

/// Directory tracking needs the compound boundaries that ordinary command
/// consumers discard. Keep them in source order alongside the decoded calls.
pub(crate) fn scoped_commands(script: &str, root: Node<'_>) -> Option<Parse> {
    if root.has_error() {
        return None;
    }
    let mut walker = Walker::new(script, true, false);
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
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        match node.kind() {
            "command_substitution" | "process_substitution" | "heredoc_body" => continue,
            // A stage without argv still consumes an incoming pipe, and
            // may feed the following compound through | or |&.
            _ if wordless_stage(script, node) => {
                let (pipeline, outgoing) = pipeline_position(node);
                walker.push_command(node, Vec::new(), false, pipeline, outgoing);
            }
            // The grammar can split a single argument at a backtick even
            // without whitespace. Its argv is unreliable in that case.
            "command" if split_argument(node) => return None,
            "if_statement" | "while_statement" | "compound_statement" | "subshell"
            | "case_statement" | "do_group" => {
                boundaries(&mut walker, node);
            }
            _ => {}
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor));
    }
    walker.finish()
}

fn boundaries(walker: &mut Walker<'_>, node: Node<'_>) {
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
        let owner = if node.kind() == "do_group" {
            node.parent().unwrap_or(node)
        } else {
            node
        };
        let pipes = closing && pipeline_position(owner).1;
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

// A redirect wraps its body, so the wrapper occupies the pipeline slot.
fn pipeline_position(mut node: Node<'_>) -> (bool, bool) {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "redirected_statement" | "negated_command" => node = parent,
            "pipeline" => {
                return (
                    true,
                    node.next_sibling()
                        .is_some_and(|n| matches!(n.kind(), "|" | "|&")),
                )
            }
            _ => break,
        }
    }
    (false, false)
}

fn wordless_stage(script: &str, node: Node<'_>) -> bool {
    match node.kind() {
        "redirected_statement" => node.child_by_field_name("body").is_none(),
        "compound_statement" => script[node.byte_range()].starts_with("(("),
        _ => false,
    }
}
