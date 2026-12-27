//! Text fed to a shell on standard input: here-documents, here-strings,
//! process substitutions, and `echo` or `printf` output.

mod display;
mod display_filters;
mod format;
mod input;
mod pipeline;
mod redirect;
mod saved;
mod shell_input;
pub(super) use saved::Reads;
mod stage;

use super::consumer::feeds_shell;
use super::nested::is_shell;
use super::{word, Text, Word};
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::redirect_words::command_words;
pub(super) use display::{printer_is_harmless, stdout_is_just_printed};
pub(in crate::shell_commands) use format::{echo_stdout, printf_stdout, Stdout};
pub(super) use input::{drain, Input};
pub(super) use pipeline::read_pipeline;
pub(super) use shell_input::read_redirect;
pub(super) use stage::{
    contains_printer, has_caller_expansion, stage_stdout, substitution_stdout, StageOutput,
};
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

pub(super) fn process_substitutions(
    source: &Text,
    nodes: &[Node<'_>],
    depth: usize,
    ifs_modified: bool,
    consumed: &mut Vec<Range<usize>>,
) -> Option<(StageOutput, bool)> {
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
    Some((output, has_caller_expansion(node)))
}

pub(super) fn words(source: &Text, command: Node<'_>) -> Vec<Word> {
    command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child))
        .collect()
}
