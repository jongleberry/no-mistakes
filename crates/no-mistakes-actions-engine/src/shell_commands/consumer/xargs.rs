//! Whether an `xargs` pipeline stage forwards stdin as arguments to a command.

use super::super::{nested, read, stdin, text, Command, Place, Script, Text, Unread, Word};
use crate::launchers::{launcher, Step};
use tree_sitter::Node;

pub(in crate::shell_commands) enum XargsTarget {
    Append(Vec<Word>),
    Unread(Text),
}

impl XargsTarget {
    pub(in crate::shell_commands) fn unread_text(&self) -> Text {
        match self {
            Self::Append(words) => Text::join(words.iter().map(|word| &word.value)),
            Self::Unread(text) => text.clone(),
        }
    }
}

pub(in crate::shell_commands) fn push_xargs(
    mut target: Vec<Word>,
    text: Text,
    place: Place,
    script: &mut Script,
) {
    if text.text.contains(['\'', '"', '\\']) {
        let value = Text::join(
            target
                .iter()
                .map(|w| &w.value)
                .chain(std::iter::once(&text)),
        );
        script.unread.push(Unread {
            value,
            parent: place.parent,
        });
        return;
    }
    text::push_split_words(&text, &mut target);
    let command = Command {
        words: target,
        array_literal: false,
        environment: Vec::new(),
        definitely_runs: true,
        failure_may_be_tolerated: false,
        backgrounded: false,
        and_dependencies: Vec::new(),
        range: None,
        parent: place.parent,
        in_command_substitution: place.command_substitution,
        in_process_substitution: place.process_substitution,
        in_subshell: place.subshell,
        subshell_scope: place.subshell_scope,
        pipeline: place.pipeline,
        prints_only: false,
        saved_output: false,
    };
    let inner = nested::scripts(&command);
    let index = script.commands.len();
    script.commands.push(command);
    let inner_place = Place {
        parent: Some(index),
        depth: place.depth + 1,
        ..place
    };
    for nested_source in inner {
        if nested_source.expanded_in_caller {
            script.unread_shell.push(Unread {
                value: nested_source.text.clone(),
                parent: Some(index),
            });
        }
        read(nested_source.text, inner_place, script);
    }
}

pub(super) fn xargs_consumer(source: &Text, node: Node<'_>) -> Option<XargsTarget> {
    let command = if node.kind() == "redirected_statement" {
        node.child_by_field_name("body")?
    } else {
        node
    };
    if command.kind() != "command" {
        return None;
    }
    let words = stdin::words(source, command);
    let (head, args) = stdin::command_head(&words)?;
    if head.base_name() != "xargs" {
        return None;
    }
    let spec = launcher("xargs")?;
    let mut complex = false;
    let mut at = 0;
    while let Some(word) = args.get(at) {
        let text = word.text();
        if text == "--" {
            at += 1;
            break;
        }
        match arg_file_step(args, at) {
            ArgFile::None => {}
            ArgFile::External => return None,
            ArgFile::Stdin(width) => {
                at += width;
                continue;
            }
            ArgFile::Dynamic(width) => {
                complex = true;
                at += width;
                continue;
            }
        }
        match spec.step(text) {
            Step::Command => break,
            Step::Option(width) => {
                if !word.literal || !is_safe_xargs_flag(text) {
                    complex = true;
                }
                at += width;
            }
            Step::Unknown => {
                complex = true;
                at += 1;
            }
        }
    }
    let target = &args[at.min(args.len())..];
    if target.is_empty() || stdin::printed_command(target).is_some() {
        return None;
    }
    if complex {
        return Some(XargsTarget::Unread(Text::join(
            target.iter().map(|word| &word.value),
        )));
    }
    Some(XargsTarget::Append(target.to_vec()))
}

enum ArgFile {
    None,
    External,
    Stdin(usize),
    Dynamic(usize),
}

fn arg_file_step(args: &[Word], at: usize) -> ArgFile {
    let word = &args[at];
    let text = word.text();
    let (width, literal, path) = if matches!(text, "-a" | "--arg-file") {
        let Some(file) = args.get(at + 1) else {
            return ArgFile::Dynamic(1);
        };
        (2, file.literal, file.text())
    } else if let Some(path) = text
        .strip_prefix("--arg-file=")
        .or_else(|| text.strip_prefix("-a").filter(|p| !p.is_empty()))
    {
        (1, word.literal, path)
    } else {
        return ArgFile::None;
    };
    if !literal {
        ArgFile::Dynamic(width)
    } else if matches!(path, "-" | "/dev/stdin" | "/dev/fd/0") {
        ArgFile::Stdin(width)
    } else {
        ArgFile::External
    }
}

pub(in crate::shell_commands) fn is_safe_xargs_flag(text: &str) -> bool {
    matches!(
        text,
        "-r" | "--no-run-if-empty" | "-t" | "--verbose" | "-P" | "--max-procs"
    ) || text.starts_with("-P")
        || text.starts_with("--max-procs=")
}
