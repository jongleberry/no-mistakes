//! Finds the strings of server configuration, from left to right.
//!
//! - `"` opens a string anywhere. `'` and a backtick open one where a word
//!   starts, and only when it holds more than one word: `'self'` and
//!   `'sha256-…='` are words of a policy.
//! - A string ends at the same quote. A quote after a backslash, a doubled `''`
//!   and the quotes of a CSP keyword do not end it.
//! - A string ends on its own line. Only a value of a CSP header, or text that
//!   starts with a directive, can go on below.
//! - A quote that opens no string is ordinary text.
use super::super::value::starts_with_directive;
use super::HeaderName;
use regex::Regex;
use std::ops::Range;
use std::sync::LazyLock;

/// A quoted CSP keyword, which a string in single quotes can hold.
static KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^'(?:self|none|script|allow-duplicates|report-sample|strict-dynamic",
        r"|inline-speculation-rules|trusted-types-eval|wasm-unsafe-eval",
        r"|unsafe-[a-z-]+|(?:nonce|sha\d+)-[^'\n]*)'"
    ))
    .expect("the keyword pattern is valid")
});

/// A string with the range it covers with its quotes.
pub(super) struct Quoted {
    pub(super) span: Range<usize>,
    pub(super) value: String,
}

/// The strings that start on the first line of `text`, and where the line ends
/// on which the last one does.
pub(super) fn read(text: &str, header_pending: bool) -> (Vec<Quoted>, usize) {
    let mut strings: Vec<Quoted> = Vec::new();
    let mut end = line_end(text, 0);
    let mut from = 0;
    while let Some((at, quote)) = next_quote(text, from..end) {
        let body = at + quote.len_utf8();
        let before = &text[strings.last().map_or(0, |last| last.span.end)..at];
        let named = header_pending || HeaderName::last_in(before).is_some();
        match find_string(text, body..end, quote, named) {
            Found::String(close) => {
                from = close + quote.len_utf8();
                end = end.max(line_end(text, from));
                strings.push(Quoted {
                    span: at..from,
                    value: unescape(&text[body..close], quote),
                });
            }
            Found::Word(close) => from = close + quote.len_utf8(),
            Found::Text => from = body,
        }
    }
    (strings, end)
}

enum Found {
    String(usize),
    /// A quoted word of a policy.
    Word(usize),
    Text,
}

/// What the quote before `line` opens.
fn find_string(text: &str, line: Range<usize>, quote: char, named: bool) -> Found {
    let body = line.start;
    let line = &text[line];
    let close = find_close(line, quote).or_else(|| line.find(quote).filter(|_| quote == '"'));
    if let Some(len) = close {
        let value = &line[..len];
        return if quote == '"' {
            Found::String(body + len)
        } else if value.contains('"') {
            Found::Text
        } else if value.contains(char::is_whitespace) {
            Found::String(body + len)
        } else {
            Found::Word(body + len)
        };
    }
    let below = &text[body..];
    find_close(below, quote)
        .filter(|&len| {
            let value = &below[..len];
            HeaderName::split(value).is_some()
                || ((named || starts_with_directive(value)) && HeaderName::last_in(value).is_none())
        })
        .map_or(Found::Text, |len| Found::String(body + len))
}

fn find_close(text: &str, quote: char) -> Option<usize> {
    let mut from = 0;
    while let Some(ch) = text[from..].chars().next() {
        let rest = &text[from..];
        from += if ch == '\\' {
            1 + rest[1..].chars().next().map_or(0, char::len_utf8)
        } else if ch != quote {
            ch.len_utf8()
        } else if quote != '\'' || from == 0 {
            return Some(from);
        } else if let Some(keyword) = KEYWORD.find(rest) {
            keyword.end()
        } else if rest.starts_with("''") {
            2
        } else {
            return Some(from);
        };
    }
    None
}

fn unescape(value: &str, quote: char) -> String {
    let value = value.replace(&format!("\\{quote}"), &quote.to_string());
    if quote == '\'' {
        value.replace("''", "'")
    } else {
        value
    }
}

fn next_quote(text: &str, within: Range<usize>) -> Option<(usize, char)> {
    let start = within.start;
    text[within]
        .char_indices()
        .map(|(at, ch)| (start + at, ch))
        .find(|&(at, ch)| match ch {
            '"' => true,
            '\'' | '`' => text[..at]
                .chars()
                .next_back()
                .is_none_or(|before| before.is_whitespace() || "=:([{,>".contains(before)),
            _ => false,
        })
}

fn line_end(text: &str, from: usize) -> usize {
    text[from..].find('\n').map_or(text.len(), |len| from + len)
}
