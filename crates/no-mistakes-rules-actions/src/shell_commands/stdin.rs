//! Text fed to a shell on standard input: here-documents, here-strings,
//! process substitutions, and `echo` or `printf` output.

mod display;
mod display_filters;
mod format;
mod input;
mod pipeline;
mod redirect;
mod stage;

use super::consumer::consumer_key;
use super::nested::is_shell;
use super::{word, Place, Script, Text, Unread, Word};
use crate::gh_api_shell::redirect_words::command_words;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
pub(super) use display::{printer_is_harmless, stdout_is_just_printed};
pub(super) use input::{drain, Input};
pub(super) use pipeline::read_pipeline;
pub(super) use stage::{contains_printer, stage_stdout, substitution_stdout, StageOutput};
use std::ops::Range;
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

pub(super) fn read_redirect(
    source: &Text,
    root: Node<'_>,
    redirect: Node<'_>,
    place: Place,
    consumed: &mut Vec<Range<usize>>,
    script: &mut Script,
) {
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
    let Some(input_consumer) = owners
        .into_iter()
        .find_map(|owner| consumer_key(source, owner, 0))
    else {
        return;
    };
    let inner_place = Place {
        stdout_printed: stdout_is_just_printed(source, root, statement, place.stdout_printed),
        ..place
    };
    let mut children = redirect
        .named_children(&mut redirect.walk())
        .collect::<Vec<_>>();
    if redirect.kind() == "herestring_redirect" {
        if let Some(text) = children.pop() {
            let (decoded, unread) =
                word::decode_expanded(source, text, place.depth, place.ifs_modified, consumed);
            push_unread(unread, place.parent, script);
            input::queue(decoded.value, inner_place, input_consumer, script);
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
        return input::queue(
            source.slice(body.byte_range()),
            inner_place,
            input_consumer,
            script,
        );
    }
    let start = source.offset(body.start_byte());
    let end = if body.end_byte() == body.start_byte() {
        start
    } else {
        source.offset(body.end_byte() - 1) + 1
    };
    let mut text = Word {
        value: Text::default(),
        literal: true,
        splits: false,
        offset: start,
        span: start..end,
    };
    let unread = word::expanded_with_depth(
        source,
        *body,
        body.byte_range(),
        place.depth,
        place.ifs_modified,
        consumed,
        &mut text,
    );
    push_unread(unread, place.parent, script);
    input::queue(text.value, inner_place, input_consumer, script);
}

fn push_unread(unread: Vec<Text>, parent: Option<usize>, script: &mut Script) {
    for value in unread {
        script.unread.push(Unread { value, parent });
    }
}

pub(super) fn process_substitutions(
    source: &Text,
    nodes: &[Node<'_>],
    depth: usize,
    ifs_modified: bool,
    consumed: &mut Vec<Range<usize>>,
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
    let output = if matches!(output, StageOutput::None) && contains_printer(source, node) {
        StageOutput::Unread(source.slice(node.byte_range()))
    } else {
        output
    };
    if matches!(
        output,
        StageOutput::Parsed(_) | StageOutput::Unread(_) | StageOutput::Suppressed
    ) {
        consumed.push(node.byte_range());
    }
    Some(output)
}

pub(super) fn words(source: &Text, command: Node<'_>) -> Vec<Word> {
    command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child))
        .collect()
}
