//! Whether an `xargs` pipeline stage forwards stdin as arguments to a command.

use super::super::{nested, read, stdin, text, Command, Place, Script, Text, Unread, Word};
use crate::launchers::{launcher, Step};
use tree_sitter::Node;

pub(in crate::shell_commands) enum XargsTarget {
    Append(Vec<Word>),
    Unread(Text),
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
        range: None,
        parent: place.parent,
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
        read(nested_source, inner_place, script);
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
        if is_complex_xargs_flag(text) || (!word.literal && text.starts_with('-')) {
            complex = true;
        }
        match spec.step(text) {
            Step::Command => break,
            Step::Option(width) => at += width,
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

fn is_complex_xargs_flag(text: &str) -> bool {
    matches!(
        text,
        "-I" | "--replace"
            | "-0"
            | "--null"
            | "-d"
            | "--delimiter"
            | "-n"
            | "--max-args"
            | "-L"
            | "--max-lines"
    ) || text.starts_with("-I")
        || text.starts_with("-d")
        || text.starts_with("-n")
        || text.starts_with("-L")
        || text.starts_with("--replace=")
        || text.starts_with("--delimiter=")
        || text.starts_with("--max-args=")
        || text.starts_with("--max-lines=")
}
