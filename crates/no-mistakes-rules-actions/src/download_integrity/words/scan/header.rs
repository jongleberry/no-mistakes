//! Function definition headers: `name()`, `name ()`, `function name` and
//! `function name()`.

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
        self.header_open = is_header(&words[..start], &rest);
        if self.header_open {
            words[start..]
                .iter_mut()
                .for_each(|word| word.header = true);
        }
    }

    /// The parentheses around a `name() (...)` body are its syntax, not part
    /// of its first command or last argument. Returns whether `ch` is one.
    pub(super) fn body_paren(&mut self, ch: char) -> bool {
        let opens = self.header_open && self.word.is_empty() && !self.word_quoted;
        let outer = match ch {
            '(' if opens || self.body_depth > 0 => {
                self.body_depth += 1;
                std::mem::take(&mut self.header_open)
            }
            ')' if self.body_depth > 0 => {
                self.body_depth -= 1;
                self.body_depth == 0
            }
            _ => false,
        };
        if outer {
            self.flush_word();
            self.index += 1;
        }
        outer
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
        if is_header(&words[..start], &rest) {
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

/// Whether `rest`, the words after `before`, is a whole header.
fn is_header(before: &[Word], rest: &[&str]) -> bool {
    let named = |name: &str| is_name(name.trim_start_matches('('));
    match *rest {
        // `function name ()`: the parentheses follow a marked name.
        ["()"] | ["(", ")"] => follows_function(before),
        [word] => word.strip_suffix("()").is_some_and(named),
        ["function", name] => is_name(name.strip_suffix("()").unwrap_or(name)),
        [name, "()"] | [name, "(", ")"] => named(name),
        [name, ")"] => name.strip_suffix('(').is_some_and(named),
        _ => false,
    }
}

/// Where the words after the leading openers and headers start.
fn opening(words: &[Word]) -> usize {
    words
        .iter()
        .take_while(|word| word.header || OPENERS.contains(&word.text.as_str()))
        .count()
}

fn follows_function(before: &[Word]) -> bool {
    matches!(before, [.., keyword, name] if keyword.text == "function" && name.header)
}

/// Bash allows most characters in a function name, but `=` makes `name=()` an
/// array assignment.
fn is_name(text: &str) -> bool {
    !text.is_empty() && !text.contains(['=', '$', '`', '"', '\'', '\\', '(', ')', '<', '>'])
}
