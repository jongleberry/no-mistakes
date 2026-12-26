//! Commands and their nearest enclosing loop, in source order. Unlike the
//! general shell command inventory, arrays are data and never executable.
use super::{command_words, parse, word, Text};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use crate::shell_words::Word;

pub(crate) struct Loop {
    pub line: usize,
    pub keyword: String,
}

pub(crate) struct Commands {
    pub loops: Vec<Loop>,
    pub calls: Vec<(Option<usize>, Vec<Word>)>,
}

/// Other shells and scripts rejected by the grammar keep each rule's
/// existing scanner, including its treatment of incomplete here-documents.
pub(crate) fn step_commands(script: &str, bourne: bool) -> Option<Commands> {
    if !bourne {
        return None;
    }
    let tree = parse::tree(&mask_github_expressions(script)?)?;
    let source = Text::whole(script);
    let mut out = Commands {
        loops: Vec::new(),
        calls: Vec::new(),
    };
    let mut pending = vec![(tree.root_node(), None)];
    while let Some((node, mut enclosing)) = pending.pop() {
        let outer = enclosing;
        match node.kind() {
            "while_statement" | "for_statement" | "c_style_for_statement" => {
                let keyword = node.child(0)?.kind();
                if matches!(keyword, "while" | "until" | "for") {
                    enclosing = Some(out.loops.len());
                    out.loops.push(Loop {
                        line: node.start_position().row + 1,
                        keyword: keyword.to_string(),
                    });
                }
            }
            "function_definition" => enclosing = None,
            "command" => {
                // The grammar accepts a stray loop terminator as a command.
                // Keep the fallback's abstention for an unbalanced script.
                if node
                    .child_by_field_name("name")
                    .is_some_and(|name| &script[name.byte_range()] == "done")
                {
                    return None;
                }
                let words = command_words(node)
                    .into_iter()
                    .map(|child| {
                        let word = word::decode(&source, child);
                        Word {
                            line: child.start_position().row + 1,
                            text: word.value.text,
                            dynamic: !word.literal,
                            unquoted_brace: false,
                        }
                    })
                    .collect::<Vec<_>>();
                if !words.is_empty() {
                    out.calls.push((enclosing, words));
                }
            }
            _ => {}
        }
        let start = pending.len();
        // A for loop evaluates its input once. Only the body belongs
        // to this loop for polling, while the enclosing loop still owns
        // the input if it runs the entire for statement repeatedly.
        let is_for = matches!(node.kind(), "for_statement" | "c_style_for_statement");
        let body = node.child_by_field_name("body");
        for child in node.named_children(&mut node.walk()) {
            let owner = if is_for && body != Some(child) {
                outer
            } else {
                enclosing
            };
            pending.push((child, owner));
        }
        pending[start..].reverse();
    }
    Some(out)
}
