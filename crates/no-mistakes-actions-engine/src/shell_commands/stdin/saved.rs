//! Identify printed scripts read later in the same shell input. This is
//! separate from display classification: an opaque sink need not be a script.
use super::redirect::{stdout_fd_state, FdTarget};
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
        // Follow the descriptor inherited from each enclosing scope. For
        // example, >&2 reaches the file in >file 2>&1 but not 2>&1 >file.
        let mut stderr = false;
        loop {
            if owns_redirect(current, node) {
                let state = stdout_fd_state(source, current.named_children(&mut current.walk()));
                match if stderr { state.fd2 } else { state.fd1 } {
                    FdTarget::File(dest) => return reused(&word::decode(source, dest)),
                    FdTarget::Closed | FdTarget::Unknown => return false,
                    FdTarget::Pipe => stderr = false,
                    FdTarget::Stderr => stderr = true,
                }
            }
            let Some(parent) = current.parent() else {
                return false;
            };
            match parent.kind() {
                "redirected_statement" | "compound_statement" | "subshell" | "list" => {
                    current = parent;
                }
                "pipeline" if stderr => current = parent,
                "pipeline" => {
                    for stage in parent.named_children(&mut parent.walk()) {
                        if stage.start_byte() < current.end_byte() || stage.kind() != "command" {
                            continue;
                        }
                        let args = words(source, stage);
                        if let Some((head, args)) = command_head(&args) {
                            // Only the count reaches a surrounding redirect.
                            if head.base_name() == "wc" {
                                return false;
                            }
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

// The grammar wraps the entire list in a redirected statement. Earlier
// operands still inherit the surrounding group's redirects.
fn owns_redirect(scope: Node<'_>, command: Node<'_>) -> bool {
    if scope.kind() != "redirected_statement" {
        return scope.kind() == "command";
    }
    scope
        .child_by_field_name("body")
        .filter(|body| body.kind() == "list")
        .and_then(|list| list.named_child(list.named_child_count().saturating_sub(1) as u32))
        .is_none_or(|last| command.start_byte() >= last.start_byte())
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
                    "cat" if pipes_to_shell(source, node) && !numbers_lines(args) => {
                        for arg in args.iter().filter(|arg| !arg.text().starts_with('-')) {
                            record(arg);
                        }
                        None
                    }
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

// Numbered lines start with a line number instead of the saved command.
fn numbers_lines(args: &[Word]) -> bool {
    args.iter().take_while(|arg| arg.text() != "--").any(|arg| {
        let flag = arg.text();
        arg.literal
            && (matches!(flag, "--number" | "--number-nonblank")
                || flag
                    .strip_prefix('-')
                    .is_some_and(|s| !s.starts_with('-') && s.contains(['n', 'b'])))
    })
}

// Only the next stage receives cat's output. A later shell or a shell
// name used as an argument (e.g. grep bash) does not execute the file.
fn pipes_to_shell(source: &Text, node: Node<'_>) -> bool {
    let Some(pipe) = node.parent().filter(|parent| parent.kind() == "pipeline") else {
        return false;
    };
    let Some(stage) = node
        .next_named_sibling()
        .filter(|next| next.kind() == "command")
    else {
        return false;
    };
    // Bash's grammar attaches a trailing redirect to the whole pipeline,
    // but it replaces stdin only for the final stage.
    if stage.next_named_sibling().is_none()
        && pipe.parent().is_some_and(|parent| {
            parent.kind() == "redirected_statement"
                && parent
                    .children_by_field_name("redirect", &mut parent.walk())
                    .any(|redirect| redirects_stdin(source, redirect))
        })
    {
        return false;
    }
    command_head(&words(source, stage)).is_some_and(|(head, args)| {
        super::is_shell(head.base_name()) && super::super::consumer::shell_reads_input(args)
    })
}

fn redirects_stdin(source: &Text, redirect: Node<'_>) -> bool {
    for child in redirect.children(&mut redirect.walk()) {
        match child.kind() {
            "file_descriptor" if &source.text[child.byte_range()] != "0" => return false,
            "<" | "<&" | "<>" | "<<" | "<<-" | "<<<" => return true,
            _ => {}
        }
    }
    false
}
