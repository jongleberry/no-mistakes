//! Identify printed scripts read later in the same shell input. This is
//! separate from display classification: an opaque sink need not be a script.
use super::{command_head, word, words, Text, Word};
use std::cell::OnceCell;
use std::collections::HashMap;
use tree_sitter::Node;

#[derive(Default)]
pub(in crate::shell_commands) struct Reads(OnceCell<HashMap<String, usize>>);

fn path(word: &Word) -> &str {
    word.text().strip_prefix("./").unwrap_or(word.text())
}

impl Reads {
    pub(in crate::shell_commands) fn saved(
        &self,
        source: &Text,
        root: Node<'_>,
        node: Node<'_>,
    ) -> bool {
        let reused = |dest: &Word| {
            let name = path(dest);
            dest.literal
                && !name.is_empty()
                && !matches!(name, "/dev/null" | "/dev/stdout" | "/dev/stderr")
                && !name.starts_with("/dev/fd/")
                && !name.starts_with("/proc/self/fd/")
                && self
                    .0
                    .get_or_init(|| last_reads(source, root))
                    .get(name)
                    .is_some_and(|offset| *offset > dest.offset)
        };
        let mut current = node;
        loop {
            if current.named_children(&mut current.walk()).any(|child| {
                child.kind() == "file_redirect"
                    && matches!(
                        super::redirect::redirect_parts(source, child),
                        (None | Some("1"), Some(">" | ">>" | ">|" | "&>" | "&>>"))
                    )
                    && child
                        .child_by_field_name("destination")
                        .is_some_and(|dest| reused(&word::decode(source, dest)))
            }) {
                return true;
            }
            let Some(parent) = current.parent() else {
                return false;
            };
            match parent.kind() {
                "redirected_statement" => current = parent,
                "pipeline" => {
                    for stage in parent.named_children(&mut parent.walk()) {
                        if stage.start_byte() < current.end_byte() || stage.kind() != "command" {
                            continue;
                        }
                        let args = words(source, stage);
                        if let Some((head, args)) = command_head(&args) {
                            if head.base_name() == "tee"
                                && args
                                    .iter()
                                    .any(|arg| !arg.text().starts_with('-') && reused(arg))
                            {
                                return true;
                            }
                        }
                    }
                    current = parent;
                }
                _ => return false,
            }
        }
    }
}

fn last_reads(source: &Text, root: Node<'_>) -> HashMap<String, usize> {
    let mut reads = HashMap::new();
    let mut record = |word: &Word| {
        let offset = reads.entry(path(word).to_owned()).or_insert(0);
        *offset = (*offset).max(word.offset);
    };
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind() == "command" {
            let args = words(source, node);
            if let Some((head, args)) = command_head(&args) {
                // A later filename argument (for example to rm) is not
                // evidence that the printed command was executed.
                let script = match head.base_name() {
                    name if super::is_shell(name) => super::super::nested::shell_file_operand(args)
                        .and_then(|index| args.get(index)),
                    "." | "source" => args.first(),
                    _ => Some(head),
                };
                if let Some(script) = script {
                    record(script);
                }
            }
        } else if node.kind() == "file_redirect"
            && node.parent().is_some_and(|parent| {
                parent.kind() == "command_substitution"
                    || parent
                        .parent()
                        .is_some_and(|outer| outer.kind() == "command_substitution")
                    || super::feeds_shell(source, parent, 0)
            })
            && node
                .children(&mut node.walk())
                .any(|child| child.kind() == "<")
        {
            if let Some(dest) = node.child_by_field_name("destination") {
                record(&word::decode(source, dest));
            }
        }
        pending.extend(node.named_children(&mut node.walk()));
    }
    reads
}
