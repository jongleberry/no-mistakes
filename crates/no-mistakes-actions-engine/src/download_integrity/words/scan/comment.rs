use super::Scan;

impl Scan<'_> {
    /// An escaped newline outside quotes joins two lines; a trailing backslash
    /// at the end of a Bourne-like script has no character after it.
    pub(super) fn line_continue(&mut self, ch: char) -> bool {
        if self.quoting.is_some() || ch != '\\' {
            return false;
        }
        if self.chars.get(self.index + 1) == Some(&'\n') {
            self.index += 2;
            self.line += 1;
            return true;
        }
        if self.index + 1 == self.chars.len() && !self.dialect.literal_backslash() {
            self.index += 1;
            return true;
        }
        false
    }

    /// `#` starts a comment only at the beginning of a word, outside quotes.
    /// The newline stays for `separator`, so a here-document opener on the
    /// same line still skips its body (`cat <<EOF # note`).
    pub(super) fn comment(&mut self, ch: char) -> bool {
        if ch != '#' || self.quoting.is_some() || self.word_quoted || !self.word.is_empty() {
            return false;
        }
        let start = self.index;
        while self.index < self.chars.len() && self.chars[self.index] != '\n' {
            // A backtick can close the substitution before its comment line ends.
            if self.in_backticks && self.chars[self.index] == '`' && !self.escaped() {
                break;
            }
            self.index += 1;
        }
        if self.collect_skips
            && !self.in_backticks
            && !start
                .checked_sub(1)
                .is_some_and(|index| self.chars[index] != '\n' && self.escaped_at(index))
            && skip_comment(&self.chars[start + 1..self.index].iter().collect::<String>())
        {
            let standalone = self.chars[..start]
                .iter()
                .rev()
                .take_while(|ch| **ch != '\n')
                .all(|ch| ch.is_whitespace());
            self.skip_lines.push(self.line + usize::from(standalone));
        }
        true
    }
}

pub fn skip_comment(comment: &str) -> bool {
    let rest = comment.trim_start();
    let Some(rest) = rest.strip_prefix("integrity-check:") else {
        return false;
    };
    let Some(rest) = rest.trim_start().strip_prefix("skip") else {
        return false;
    };
    if !rest.starts_with(char::is_whitespace) {
        return false;
    }
    let Some(rest) = rest.trim_start().strip_prefix("reason=") else {
        return false;
    };
    let slug = rest.trim_end();
    let mut chars = slug.chars();
    chars.next().is_some_and(|ch| ch.is_ascii_alphanumeric())
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        && !slug.contains(char::is_whitespace)
}
