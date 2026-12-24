use super::Scan;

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

fn skip_arithmetic(chars: &[char], mut index: usize, line: &mut usize) -> usize {
    index += 2;
    let mut depth = 2i32;
    while index < chars.len() && depth > 0 {
        let ch = chars[index];
        if ch == '\n' {
            *line += 1;
        }
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
        }
        index += 1;
    }
    index
}
