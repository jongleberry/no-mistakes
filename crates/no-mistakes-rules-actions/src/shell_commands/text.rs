//! Shell text together with where each of its bytes is in the top script.
//! Quote removal shortens text, so a position cannot be computed afterwards.

use crate::docker_build_secrets::secret_expr::expr_close;
use std::ops::Range;

#[derive(Clone, Default)]
pub struct Text {
    pub text: String,
    /// For each byte of `text`, its byte offset in the top script.
    pub(super) at: Vec<usize>,
}

impl Text {
    /// The top script itself.
    pub(super) fn whole(source: &str) -> Self {
        Self {
            text: source.to_owned(),
            at: (0..source.len()).collect(),
        }
    }

    /// Where byte `index` of `text` is in the top script.
    pub fn offset(&self, index: usize) -> usize {
        self.at
            .get(index)
            .or_else(|| self.at.last())
            .copied()
            .unwrap_or(0)
    }

    pub(super) fn slice(&self, range: Range<usize>) -> Self {
        Self {
            text: self.text[range.clone()].to_owned(),
            at: self.at[range].to_vec(),
        }
    }

    pub(super) fn push(&mut self, ch: char, at: usize) {
        self.text.push(ch);
        self.at.resize(self.text.len(), at);
    }

    /// Text written at `at`, byte for byte.
    pub(super) fn push_from(&mut self, source: &Text, range: Range<usize>) {
        self.text.push_str(&source.text[range.clone()]);
        self.at.extend_from_slice(&source.at[range]);
    }

    pub(super) fn push_text(&mut self, other: &Text) {
        self.text.push_str(&other.text);
        self.at.extend_from_slice(&other.at);
    }

    pub(super) fn trim_end_newlines(&mut self) {
        let len = self.text.trim_end_matches('\n').len();
        self.text.truncate(len);
        self.at.truncate(len);
    }

    pub(super) fn has_ascii_whitespace(&self) -> bool {
        self.text.bytes().any(|b| b.is_ascii_whitespace())
    }

    /// Unescape `source[range]` with one of the quoting styles.
    pub(super) fn push_unescaped(
        &mut self,
        source: &Text,
        range: Range<usize>,
        style: fn(&str, &mut dyn FnMut(usize, char)),
    ) {
        let start = range.start;
        style(&source.text[range], &mut |index, ch| {
            self.push(ch, source.offset(start + index));
        });
    }

    /// Undo the byte-for-byte GitHub expression mask in text decoded from a
    /// masked script. Only bytes whose original positions are inside a closed
    /// expression are restored; ordinary underscores and shell escapes are
    /// left as decoding produced them.
    pub(crate) fn restore_masked_github_expressions(&self, original: &str) -> String {
        if !original.contains("${{") || !self.text.contains('_') {
            return self.text.clone();
        }
        let original_bytes = original.as_bytes();
        let mut expression = vec![false; original_bytes.len()];
        let mut at = 0;
        while let Some(rel) = original[at..].find("${{") {
            let start = at + rel;
            let Some(end) = expr_close(&original[start + 3..]) else {
                break;
            };
            let close = start + 3 + end + 2;
            expression[start..close].fill(true);
            at = close;
        }
        let mut restored = self.text.as_bytes().to_vec();
        for (index, byte) in restored.iter_mut().enumerate() {
            let source = self.offset(index);
            if *byte == b'_' && expression.get(source) == Some(&true) {
                *byte = original_bytes[source];
            }
        }
        String::from_utf8(restored).unwrap_or_else(|_| self.text.clone())
    }

    /// `eval` and `ssh` join their arguments with spaces.
    pub(super) fn join<'a>(parts: impl Iterator<Item = &'a Text>) -> Self {
        let mut joined = Self::default();
        for (index, part) in parts.enumerate() {
            if index > 0 {
                joined.push(' ', joined.at.last().copied().unwrap_or(0));
            }
            joined.push_from(part, 0..part.text.len());
        }
        joined
    }
}

pub(super) fn push_split_words(text: &Text, words: &mut Vec<super::Word>) {
    let mut push = |from: usize, to: usize| {
        let start = text.offset(from);
        let end = if to == from {
            start
        } else {
            text.offset(to - 1) + 1
        };
        words.push(super::Word {
            value: text.slice(from..to),
            literal: false,
            splits: true,
            offset: start,
            span: start..end,
        });
    };
    let mut start = None;
    for (index, ch) in text.text.char_indices() {
        if ch.is_ascii_whitespace() {
            if let Some(from) = start.take() {
                push(from, index);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        push(from, text.text.len());
    }
}
