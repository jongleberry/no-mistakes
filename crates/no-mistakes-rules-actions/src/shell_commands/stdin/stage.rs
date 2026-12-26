//! Stdout extraction for pipeline stages, compound groups, subshells, and
//! substitutions produced by `echo` or `printf`.

use super::super::{word, Text};
use super::format::{self, Stdout};
use super::printed_command;
use crate::gh_api_shell::redirect_words::command_words;
use tree_sitter::Node;

pub(in crate::shell_commands) enum StageOutput {
    Parsed(Text),
    Unread(Text),
    Suppressed,
    None,
}

pub(super) fn redirects_stdout(source: &Text, redirect: Node<'_>) -> bool {
    if redirect.kind() != "file_redirect" {
        return false;
    }
    let mut fd = None;
    let mut op = None;
    let mut cursor = redirect.walk();
    for child in redirect.children(&mut cursor) {
        match child.kind() {
            "file_descriptor" => fd = Some(&source.text[child.byte_range()]),
            ">" | ">>" | ">|" | ">&" | ">&-" | "&>" | "&>>" => op = Some(child.kind()),
            _ => {}
        }
    }
    match op {
        Some("&>" | "&>>") => true,
        Some(">" | ">>" | ">|" | ">&" | ">&-") => fd.is_none_or(|d| d == "1"),
        _ => false,
    }
}

pub(in crate::shell_commands) fn contains_printer(source: &Text, node: Node<'_>) -> bool {
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        if current.kind() == "heredoc_body" {
            continue;
        }
        if current.kind() == "command" {
            let words = super::words(source, current);
            if printed_command(&words).is_some() {
                return true;
            }
        }
        pending.extend(current.named_children(&mut current.walk()));
    }
    false
}

pub(in crate::shell_commands) fn stage_stdout(
    source: &Text,
    node: Node<'_>,
    depth: usize,
) -> StageOutput {
    match node.kind() {
        "command" => command_stdout(source, node, depth),
        "redirected_statement" => {
            if node
                .children_by_field_name("redirect", &mut node.walk())
                .any(|child| redirects_stdout(source, child))
            {
                return StageOutput::Suppressed;
            }
            match node.child_by_field_name("body") {
                Some(body) => stage_stdout(source, body, depth),
                None => StageOutput::None,
            }
        }
        "compound_statement" | "subshell" | "command_substitution" | "process_substitution" => {
            group_stdout(source, node, depth)
        }
        _ => StageOutput::None,
    }
}

pub(in crate::shell_commands) fn substitution_stdout(
    source: &Text,
    node: Node<'_>,
    depth: usize,
) -> StageOutput {
    match stage_stdout(source, node, depth) {
        StageOutput::Parsed(mut text) => {
            text.trim_end_newlines();
            StageOutput::Parsed(text)
        }
        other => other,
    }
}

fn command_stdout(source: &Text, node: Node<'_>, depth: usize) -> StageOutput {
    if node
        .named_children(&mut node.walk())
        .any(|child| redirects_stdout(source, child))
    {
        return StageOutput::Suppressed;
    }
    let (words, pending_unread) = word::decode_command(source, &command_words(node), depth);
    let Some((printer, args)) = printed_command(&words) else {
        return StageOutput::None;
    };
    if !pending_unread.is_empty() {
        return StageOutput::Unread(Text::join(pending_unread.iter()));
    }
    let output = match printer {
        super::Printer::Echo => format::echo_stdout(args),
        super::Printer::Printf => format::printf_stdout(args),
    };
    match output {
        Some(Stdout::Parsed(text)) => StageOutput::Parsed(text),
        Some(Stdout::Unread(text)) => StageOutput::Unread(text),
        None => StageOutput::Suppressed,
    }
}

fn group_stdout(source: &Text, node: Node<'_>, depth: usize) -> StageOutput {
    let mut parsed = Text::default();
    let mut has_parsed = false;
    let mut unread = Vec::new();
    for child in node.named_children(&mut node.walk()) {
        if child.kind() == "comment" {
            continue;
        }
        match stage_stdout(source, child, depth) {
            StageOutput::Parsed(text) => {
                parsed.push_text(&text);
                has_parsed = true;
            }
            StageOutput::Unread(text) => unread.push(text),
            StageOutput::Suppressed => {}
            StageOutput::None => return StageOutput::None,
        }
    }
    if !unread.is_empty() {
        if has_parsed {
            unread.insert(0, parsed);
        }
        return StageOutput::Unread(Text::join(unread.iter()));
    }
    if has_parsed {
        StageOutput::Parsed(parsed)
    } else {
        StageOutput::Suppressed
    }
}
