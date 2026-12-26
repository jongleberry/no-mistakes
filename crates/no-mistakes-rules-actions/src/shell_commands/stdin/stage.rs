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

enum StdoutRedirect {
    None,
    Suppress,
    Unknown,
}

fn stdout_redirect(source: &Text, redirect: Node<'_>) -> StdoutRedirect {
    if redirect.kind() != "file_redirect" {
        return StdoutRedirect::None;
    }
    let (mut fd, mut op) = (None, None);
    for child in redirect.children(&mut redirect.walk()) {
        match child.kind() {
            "file_descriptor" => fd = Some(&source.text[child.byte_range()]),
            ">" | ">>" | ">|" | ">&" | ">&-" | "&>" | "&>>" => op = Some(child.kind()),
            _ => {}
        }
    }
    let targets = matches!(op, Some("&>" | "&>>"))
        || (matches!(op, Some(">" | ">>" | ">|" | ">&" | ">&-")) && fd.is_none_or(|d| d == "1"));
    if !targets {
        return StdoutRedirect::None;
    }
    if op == Some(">&-") {
        return StdoutRedirect::Suppress;
    }
    let Some(dest) = redirect
        .child_by_field_name("destination")
        .map(|node| word::decode(source, node))
        .filter(|word| word.literal)
    else {
        return StdoutRedirect::Unknown;
    };
    match (op, dest.text()) {
        (Some(">&"), "1") => StdoutRedirect::None,
        (Some(">&"), "2") => StdoutRedirect::Suppress,
        (Some(">&"), _) => StdoutRedirect::Unknown,
        (_, "/dev/stdout" | "/dev/fd/1" | "/proc/self/fd/1") => StdoutRedirect::None,
        _ => StdoutRedirect::Suppress,
    }
}

fn redirect_output<'a>(
    source: &Text,
    node: Node<'_>,
    redirects: impl Iterator<Item = Node<'a>>,
) -> Option<StageOutput> {
    let (mut suppress, mut unknown) = (false, false);
    for redirect in redirects {
        match stdout_redirect(source, redirect) {
            StdoutRedirect::Suppress => suppress = true,
            StdoutRedirect::Unknown => unknown = true,
            StdoutRedirect::None => {}
        }
    }
    if unknown {
        return Some(if contains_printer(source, node) {
            StageOutput::Unread(source.slice(node.byte_range()))
        } else {
            StageOutput::None
        });
    }
    suppress.then_some(StageOutput::Suppressed)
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
    ifs_modified: bool,
) -> StageOutput {
    match node.kind() {
        "command" => command_stdout(source, node, depth, ifs_modified),
        "redirected_statement" => {
            if let Some(output) = redirect_output(
                source,
                node,
                node.children_by_field_name("redirect", &mut node.walk()),
            ) {
                return output;
            }
            match node.child_by_field_name("body") {
                Some(body) => stage_stdout(source, body, depth, ifs_modified),
                None => StageOutput::None,
            }
        }
        "compound_statement" | "subshell" | "command_substitution" | "process_substitution" => {
            group_stdout(source, node, depth, ifs_modified)
        }
        _ => StageOutput::None,
    }
}

pub(in crate::shell_commands) fn substitution_stdout(
    source: &Text,
    node: Node<'_>,
    depth: usize,
    ifs_modified: bool,
) -> StageOutput {
    match stage_stdout(source, node, depth, ifs_modified) {
        StageOutput::Parsed(mut text) => {
            text.trim_end_newlines();
            StageOutput::Parsed(text)
        }
        other => other,
    }
}

fn command_stdout(source: &Text, node: Node<'_>, depth: usize, ifs_modified: bool) -> StageOutput {
    if let Some(output) = redirect_output(source, node, node.named_children(&mut node.walk())) {
        return output;
    }
    let (words, pending_unread) =
        word::decode_command(source, &command_words(node), depth, ifs_modified);
    let Some((printer, args)) = printed_command(&words) else {
        return StageOutput::None;
    };
    if !pending_unread.is_empty() {
        return StageOutput::Unread(Text::join(
            args.iter().map(|w| &w.value).chain(pending_unread.iter()),
        ));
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

fn group_stdout(source: &Text, node: Node<'_>, depth: usize, ifs_modified: bool) -> StageOutput {
    let mut parsed = Text::default();
    let mut has_parsed = false;
    let mut unread = Vec::new();
    for child in node.named_children(&mut node.walk()) {
        if child.kind() == "comment" {
            continue;
        }
        match stage_stdout(source, child, depth, ifs_modified) {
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
