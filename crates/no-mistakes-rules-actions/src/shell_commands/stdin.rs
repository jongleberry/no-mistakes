//! Text fed to a shell on standard input: here-documents, here-strings,
//! process substitutions, and `echo` or `printf` output.

mod format;
mod stage;

use super::consumer::{feeds_shell, pipeline_consumer, Consumer, XargsTarget};
use super::nested::is_shell;
use super::{read, word, Place, Script, Text, Unread, Word};
use crate::gh_api_shell::redirect_words::command_words;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
pub(super) use stage::{contains_printer, stage_stdout, substitution_stdout, StageOutput};
use tree_sitter::Node;

pub(super) enum Printer {
    Echo,
    Printf,
}

/// Unwrap leading shell wrappers and return the index of the command head.
fn command_head_index(words: &[Word]) -> Option<usize> {
    let wrapped: Vec<_> = words
        .iter()
        .map(|word| WrapperWord {
            text: word.text(),
            dynamic: !word.literal,
            may_split: word.splits,
        })
        .collect();
    let WrapperOutcome::Command(command) = read_wrappers(&wrapped) else {
        return None;
    };
    (command.command_index < words.len()).then_some(command.command_index)
}

/// Unwrap leading shell wrappers and return the command head and its arguments.
pub(super) fn command_head(words: &[Word]) -> Option<(&Word, &[Word])> {
    let index = command_head_index(words)?;
    Some((&words[index], &words[index + 1..]))
}

/// Unwrap leading shell wrappers and identify `echo` or `printf`.
pub(super) fn printed_command(words: &[Word]) -> Option<(Printer, &[Word])> {
    let (first, args) = command_head(words)?;
    let printer = match first.base_name() {
        "echo" => Printer::Echo,
        "printf" => Printer::Printf,
        _ => return None,
    };
    Some((printer, args))
}

pub(super) fn read_redirect(source: &Text, redirect: Node<'_>, place: Place, script: &mut Script) {
    let Some(statement) = redirect.parent() else {
        return;
    };
    // `cat <<EOF | bash` puts the pipe inside the redirect.
    let mut owners = vec![redirect];
    match statement.child_by_field_name("body") {
        Some(body) if body.kind() == "list" => {
            owners.extend(body.named_child(body.named_child_count().saturating_sub(1) as u32));
        }
        Some(body) => owners.push(body),
        None => owners.push(statement),
    }
    if !owners
        .into_iter()
        .any(|owner| feeds_shell(source, owner, 0))
    {
        return;
    }
    let mut children = redirect
        .named_children(&mut redirect.walk())
        .collect::<Vec<_>>();
    if redirect.kind() == "herestring_redirect" {
        if let Some(text) = children.pop() {
            run(word::decode(source, text).value, place, script);
        }
        return;
    }
    let quoted = children.iter().any(|child| {
        child.kind() == "heredoc_start"
            && source.text[child.byte_range()].contains(['\'', '"', '\\'])
    });
    let Some(body) = children.iter().find(|child| child.kind() == "heredoc_body") else {
        return;
    };
    if quoted {
        return run(source.slice(body.byte_range()), place, script);
    }
    let mut text = Word {
        value: Text::default(),
        literal: true,
        splits: false,
        offset: source.offset(body.start_byte()),
    };
    word::expanded(source, *body, body.byte_range(), &mut text);
    run(text.value, place, script);
}

pub(super) fn read_pipeline(source: &Text, pipeline: Node<'_>, place: Place, script: &mut Script) {
    let stages: Vec<_> = pipeline.named_children(&mut pipeline.walk()).collect();
    for (index, stage) in stages.iter().enumerate() {
        let Some(consumer) = pipeline_consumer(source, &stages[index + 1..]) else {
            continue;
        };
        let output = stage_stdout(source, *stage, place.depth, place.ifs_modified);
        match (consumer, output) {
            (Consumer::Shell, StageOutput::Parsed(text)) => run(text, place, script),
            (Consumer::Xargs(XargsTarget::Append(target_words)), StageOutput::Parsed(text)) => {
                super::consumer::push_xargs(target_words, text, place, script);
            }
            (consumer @ Consumer::Xargs(XargsTarget::Unread(_)), StageOutput::Parsed(text)) => {
                script.unread.push(Unread {
                    value: unread_value(&consumer, text),
                    parent: place.parent,
                });
            }
            (consumer, StageOutput::Unread(text)) => script.unread.push(Unread {
                value: unread_value(&consumer, text),
                parent: place.parent,
            }),
            (consumer, StageOutput::None) if contains_printer(source, *stage) => {
                script.unread.push(Unread {
                    value: unread_value(&consumer, source.slice(stage.byte_range())),
                    parent: place.parent,
                });
            }
            (_, StageOutput::Suppressed | StageOutput::None) => {}
        }
    }
}

fn unread_value(consumer: &Consumer, text: Text) -> Text {
    match consumer {
        Consumer::Shell => text,
        Consumer::Xargs(target) => Text::join([&target.unread_text(), &text].into_iter()),
    }
}

pub(super) fn process_substitutions(
    source: &Text,
    nodes: &[Node<'_>],
    depth: usize,
    ifs_modified: bool,
) -> Option<StageOutput> {
    let raw_words: Vec<Word> = nodes.iter().map(|&n| word::decode(source, n)).collect();
    let head_index = command_head_index(&raw_words)?;
    let head = &raw_words[head_index];
    let rest = &raw_words[head_index + 1..];
    let arg_nodes = &nodes[head_index + 1..];
    let operand_index = match head.base_name() {
        "source" | "." => usize::from(rest.first().is_some_and(|w| w.text() == "--")),
        name if is_shell(name) => super::nested::shell_file_operand(rest)?,
        _ => return None,
    };
    let &node = arg_nodes.get(operand_index)?;
    if node.kind() != "process_substitution" || !source.text[node.byte_range()].starts_with("<(") {
        return None;
    }
    let output = stage_stdout(source, node, depth, ifs_modified);
    if matches!(output, StageOutput::None) && contains_printer(source, node) {
        Some(StageOutput::Unread(source.slice(node.byte_range())))
    } else {
        Some(output)
    }
}

fn run(source: Text, place: Place, script: &mut Script) {
    let inner = Place {
        depth: place.depth + 1,
        ..place
    };
    read(source, inner, script);
}

pub(super) fn words(source: &Text, command: Node<'_>) -> Vec<Word> {
    command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child))
        .collect()
}
