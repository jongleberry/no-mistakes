use super::Scan;
use crate::download_integrity::words::skip_arithmetic;

impl Scan<'_> {
    /// `(( ... ))` is an arithmetic command, not a here-document. A shift
    /// inside it must not swallow the rest of the step.
    pub(super) fn arithmetic(&mut self) -> bool {
        if self.quoting.is_some()
            || !self.word.is_empty()
            || !self.current.words.is_empty()
            || self.chars.get(self.index) != Some(&'(')
            || self.chars.get(self.index + 1) != Some(&'(')
        {
            return false;
        }
        let (start, line) = (self.index, self.line);
        self.index = skip_arithmetic(self.chars, self.index, &mut self.line);
        self.arithmetic_ranges.push(start..self.index);
        self.record_inner(start + 2, self.index, line);
        self.wordless_stage = true;
        true
    }
}
