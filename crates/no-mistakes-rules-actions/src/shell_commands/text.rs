//! Shell text together with where each of its bytes is in the top script.
//! Quote removal shortens text, so a position cannot be computed afterwards.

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

    /// Flatten newlines to spaces for `xargs` argument lists while keeping offsets.
    pub(super) fn newlines_to_spaces(&self) -> Self {
        let text = self.text.replace('\n', " ");
        Self {
            text,
            at: self.at.clone(),
        }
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
