//! The text of a TypeScript or JavaScript syntax error.

use oxc_diagnostics::OxcDiagnostic;
use std::fmt::Display;

const LABEL: &str = "syntax error: ";

/// `line:column: syntax error: message (details)` for the first diagnostic.
///
/// The details are the other places the parser names, such as an opening
/// bracket, and its advice. The parser does not know the repository root, so the
/// text has no path. [`located`] puts the path in front of it.
pub fn describe(source: &str, diagnostics: &[OxcDiagnostic]) -> String {
    let Some(error) = diagnostics.first() else {
        return format!("{LABEL}the parser stopped without a message");
    };
    let message = printable(&error.message);
    let details = details(source, error);
    match error.labels.first() {
        Some(label) => {
            let place = position(source, label.offset() as usize);
            format!("{place}: {LABEL}{message}{details}")
        }
        None => format!("{LABEL}{message}{details}"),
    }
}

/// The first label is left out: its place is in front, and its text repeats the
/// message ("Expected `:` but found `<`", "`:` expected").
fn details(source: &str, error: &OxcDiagnostic) -> String {
    let places = error.labels.iter().skip(1).map(|label| {
        let place = position(source, label.offset() as usize);
        format!("{}: {place}", printable(label.label().unwrap_or("see")))
    });
    let advice = error.help.iter().map(|help| printable(help));
    let details: Vec<_> = places.chain(advice).collect();
    if details.is_empty() {
        return String::new();
    }
    format!(" ({})", details.join("; "))
}

/// The text of a parse failure that names its file once, as `path`.
///
/// `error` can already hold a path: a failure passes through several callers.
pub fn located(path: impl Display, error: &str) -> String {
    match unlocated(error) {
        Some(text) if text.starts_with(LABEL) => format!("{path}: {text}"),
        Some(text) => format!("{path}:{text}"),
        None => format!("failed to parse {path}: {error}"),
    }
}

/// The part of `error` that starts at the position, or `None` when `error` is
/// not a syntax error.
pub fn unlocated(error: &str) -> Option<&str> {
    let label = error.find(LABEL)?;
    let Some(before) = error[..label].strip_suffix(": ") else {
        return (label == 0).then_some(error);
    };
    let is_position = |c: char| c.is_ascii_digit() || c == ':';
    let start = before.trim_end_matches(is_position).len();
    let start = start + usize::from(before[start..].starts_with(':'));
    let position = &before[start..];
    let text = if position.contains(':') { start } else { label };
    Some(&error[text..])
}

/// Splits a syntax error into its `line:column`, if it has one, and its text.
/// Any other error has no position.
pub fn split_position(error: &str) -> (Option<&str>, &str) {
    match unlocated(error) {
        Some(text) if text.starts_with(LABEL) => (None, text),
        Some(text) => text
            .split_once(": ")
            .map_or((None, text), |(position, text)| (Some(position), text)),
        None => (None, error),
    }
}

/// The parser quotes the source, which can hold a control character.
fn printable(message: &str) -> String {
    let mut text = String::with_capacity(message.len());
    for character in message.chars() {
        if character.is_control() {
            text.extend(character.escape_default());
        } else {
            text.push(character);
        }
    }
    text
}

/// The `line:column` of a byte offset, with the column in characters.
fn position(source: &str, offset: usize) -> String {
    let before = &source.as_bytes()[..offset.min(source.len())];
    let line_start = before
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |newline| newline + 1);
    let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
    let column = String::from_utf8_lossy(&before[line_start..])
        .chars()
        .count()
        + 1;
    format!("{line}:{column}")
}

#[cfg(test)]
mod tests;
