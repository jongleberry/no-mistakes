//! Environment-file writes in a shell script.

use super::env_write_redirects::{stdout_write, StdoutWrite};
use super::nested::executable;
use super::stdin::{echo_stdout, Stdout};
use super::{word, Script, Text, Word};
use crate::redirect_words::command_words;
use tree_sitter::Node;

mod tee;
pub(super) use tee::{write as tee_write, TeeWrite};

/// Names a command may export to later steps. `unknown` means the shape of the
/// write cannot be read, so any inherited name may change.
pub struct EnvWrite {
    pub names: Vec<String>,
    pub unknown: bool,
}

pub(super) fn read_redirected(source: &Text, node: Node<'_>, script: &mut Script) {
    let mut command = None;
    for child in node.named_children(&mut node.walk()) {
        if child.kind() == "command" {
            command = Some(child);
        }
    }
    match stdout_write(source, node) {
        StdoutWrite::Env => {}
        StdoutWrite::Other => return,
        StdoutWrite::Unknown => {
            script.env_writes.push(EnvWrite {
                names: Vec::new(),
                unknown: true,
            });
            return;
        }
    }
    let Some(command) = command else {
        script.env_writes.push(EnvWrite {
            names: Vec::new(),
            unknown: true,
        });
        return;
    };
    let words: Vec<_> = command_words(command)
        .into_iter()
        .map(|child| word::decode(source, child))
        .collect();
    let Some(executable) = executable(&words, 0) else {
        script.env_writes.push(EnvWrite {
            names: Vec::new(),
            unknown: true,
        });
        return;
    };
    let write = match words.get(executable).map(Word::base_name) {
        Some("echo") => echo_write(&words[executable + 1..]),
        Some("printf") => printf_write(&words[executable + 1..]),
        _ => EnvWrite {
            names: Vec::new(),
            unknown: true,
        },
    };
    if write.unknown || !write.names.is_empty() {
        script.env_writes.push(write);
    }
}

pub(super) fn write_from_text(text: &Text) -> EnvWrite {
    let mut out = EnvWrite {
        names: Vec::new(),
        unknown: false,
    };
    names_in_text(&text.text, &mut out);
    out
}

pub(super) fn unknown_write() -> EnvWrite {
    EnvWrite {
        names: Vec::new(),
        unknown: true,
    }
}

fn echo_write(words: &[Word]) -> EnvWrite {
    let mut out = EnvWrite {
        names: Vec::new(),
        unknown: false,
    };
    if words.iter().any(|word| !word.literal) {
        out.unknown = true;
        return out;
    }
    match echo_stdout(words) {
        Some(Stdout::Parsed(text)) => names_in_text(&text.text, &mut out),
        Some(Stdout::Unread(_)) => out.unknown = true,
        None => {}
    }
    out
}

fn printf_write(words: &[Word]) -> EnvWrite {
    let mut out = EnvWrite {
        names: Vec::new(),
        unknown: false,
    };
    let Some(format) = words
        .iter()
        .find(|word| !matches!(word.text(), "-v" | "--"))
    else {
        out.unknown = true;
        return out;
    };
    if !format.literal || format.text().contains('%') {
        out.unknown = true;
        return out;
    }
    let Some(output) = printf_output(format.text()) else {
        out.unknown = true;
        return out;
    };
    names_in_text(&output, &mut out);
    out
}

fn printf_output(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'f' => out.push('\x0c'),
            'v' => out.push('\x0b'),
            '\\' => out.push('\\'),
            _ => return None,
        }
    }
    Some(out)
}

fn names_in_text(text: &str, out: &mut EnvWrite) {
    for token in text.split_whitespace() {
        if let Some((name, delimiter)) = token.split_once("<<") {
            if valid_name(name) && !delimiter.is_empty() {
                out.names.push(name.to_owned());
            } else {
                out.unknown = true;
            }
            continue;
        }
        let Some((name, _)) = token.split_once('=') else {
            continue;
        };
        if valid_name(name) {
            out.names.push(name.to_owned());
        } else {
            out.unknown = true;
        }
    }
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch == '_' || ch.is_ascii_alphabetic())
        && chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
}
