//! Grouped stdout whose bytes are redirected to an environment file.

use super::{valid_name, EnvWrite};
use crate::redirect_words::command_words;
use crate::shell_commands::nested::executable;
use crate::shell_commands::stdin::{echo_stdout, Stdout};
use crate::shell_commands::{word, Text, Word};
use tree_sitter::Node;

/// Read the multiline `NAME<<delimiter` protocol when a brace group or
/// subshell emits it. Arbitrary output before the delimiter is protocol data,
/// not another environment assignment; output after it is read normally.
pub(super) fn write(source: &Text, node: Node<'_>) -> EnvWrite {
    let mut out = EnvWrite {
        names: Vec::new(),
        unknown: false,
    };
    let mut delimiter: Option<String> = None;
    for child in node.named_children(&mut node.walk()) {
        if child.kind() == "comment" {
            continue;
        }
        if child.kind() != "command" {
            if delimiter.is_none() {
                out.unknown = true;
            }
            continue;
        }
        let words: Vec<Word> = command_words(child)
            .into_iter()
            .map(|part| word::decode(source, part))
            .collect();
        let Some(index) = executable(&words, 0) else {
            if delimiter.is_none() {
                out.unknown = true;
            }
            continue;
        };
        let head = &words[index];
        let args = &words[index + 1..];
        match head.base_name() {
            "echo" => match echo_stdout(args) {
                Some(Stdout::Parsed(text)) => read_lines(&text.text, &mut out, &mut delimiter),
                Some(Stdout::Unread(_)) if delimiter.is_some() => {}
                Some(Stdout::Unread(_)) => out.unknown = true,
                None => {}
            },
            _ if delimiter.is_some() => {}
            _ => out.unknown = true,
        }
    }
    if delimiter.is_some() {
        out.unknown = true;
    }
    out
}

fn read_lines(text: &str, out: &mut EnvWrite, delimiter: &mut Option<String>) {
    for line in text.lines() {
        if let Some(active) = delimiter.clone() {
            if line.trim_end() == active {
                *delimiter = None;
            }
            continue;
        }
        let Some(token) = line.split_whitespace().next() else {
            continue;
        };
        if let Some((name, marker)) = token.split_once("<<") {
            if valid_name(name) && !marker.is_empty() {
                out.names.push(name.to_owned());
                *delimiter = Some(marker.to_owned());
            } else {
                out.unknown = true;
            }
            continue;
        }
        super::names_in_text(line, out);
    }
}
