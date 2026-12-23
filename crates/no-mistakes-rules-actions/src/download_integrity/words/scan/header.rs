//! Function definition headers: `name()`, `name ()`, `function name` and
//! `function name()`.
//!
//! This stays in the word scanner rather than `tree-sitter-bash` because the
//! rules that share it need each command's words as Bash splits them; reading
//! headers from the grammar means replacing that reader for all of them.

use super::Scan;
use crate::download_integrity::words::Word;

/// Words a definition can directly follow.
const OPENERS: &[&str] = &[
    "!", "{", "(", "if", "elif", "then", "else", "do", "while", "until", "time",
];

impl Scan<'_> {
    /// Mark the header that the unquoted word just added completes.
    pub(super) fn mark_header(&mut self) {
        let words = &mut self.current.words;
        let start = opening(words);
        let rest = longest(&words[start..]);
        self.header_open = is_header(&rest);
        if self.header_open {
            words[start..]
                .iter_mut()
                .for_each(|word| word.header = true);
        }
    }

    /// `name()(body)` and `name(){` glue the body to the header: end the word
    /// at the `)` of a header.
    pub(super) fn end_header(&mut self) {
        if self.word_quoted {
            return;
        }
        let words = &self.current.words;
        let start = opening(words);
        let mut rest = longest(&words[start..]);
        rest.push(&self.word);
        if is_header(&rest) {
            self.flush_word();
        }
    }
}

/// The words that could be a header. One has at most three, so a fourth rules
/// it out and the rest of a long command is not copied.
fn longest(words: &[Word]) -> Vec<&str> {
    words
        .iter()
        .take(4)
        .map(|word| word.text.as_str())
        .collect()
}

/// Whether `rest` is a whole header.
fn is_header(rest: &[&str]) -> bool {
    let named = |name: &str| is_name(name.trim_start_matches('('));
    match *rest {
        [word] => word.strip_suffix("()").is_some_and(named),
        ["function", name] => is_name(name.strip_suffix("()").unwrap_or(name)),
        [name, "()"] | [name, "(", ")"] => named(name),
        [name, ")"] => name.strip_suffix('(').is_some_and(named),
        ["function", name, ")"] => name.strip_suffix('(').is_some_and(is_name),
        _ => false,
    }
}

/// Where the words after the leading openers and headers start.
pub(super) fn opening(words: &[Word]) -> usize {
    words
        .iter()
        .take_while(|word| word.header || OPENERS.contains(&word.text.as_str()))
        .count()
}

/// Bash allows most characters in a function name, but `=` makes `name=()` an
/// array assignment.
fn is_name(text: &str) -> bool {
    !text.is_empty() && !text.contains(['=', '$', '`', '"', '\'', '\\', '(', ')', '<', '>'])
}
