/// The quotes a word written in `"…"` hands on to a shell that runs it, and
/// where the word's expansions sit among them.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ScriptQuotes {
    /// A `\"` was kept.
    escaped: bool,
    /// A `\"`, `\\`, `\$`, or `` \` `` inside `"…"` was kept by the tree reader.
    double_escaped: bool,
    double: bool,
    single: bool,
    /// An expansion between the script's own double quotes.
    inside: bool,
    outside: bool,
}

impl ScriptQuotes {
    /// The character at `index`, kept inside the `quote` string.
    pub(super) fn kept(&mut self, quote: char, chars: &[char], index: usize) {
        // GitHub puts an expression in before any shell reads the quotes, so
        // neither `'…'` nor a backslash keeps one literal.
        self.outside |= chars[index..].starts_with(&['$', '{', '{']);
        if quote != '"' {
            return;
        }
        let before = chars[..index].iter().rev();
        let backslashes = before.take_while(|ch| **ch == '\\').count();
        // Bash halves the run: the script sees an unescaped quote only here.
        if chars[index] == '"' {
            self.escaped = true;
            self.double ^= !self.single && backslashes % 4 == 1;
        } else if chars[index] == '\'' {
            self.single ^= !self.double && matches!(backslashes % 4, 0 | 3);
        }
    }

    pub(super) fn expansion(&mut self, quoting: Option<char>) {
        if quoting == Some('"') && self.double {
            self.inside = true;
        } else {
            self.outside = true;
        }
    }

    /// The word holds a `\"` written inside `"…"`.
    pub(super) fn escaped(&self) -> bool {
        self.escaped
    }

    pub(super) fn mark_double_escaped(&mut self) {
        self.double_escaped = true;
    }

    pub(super) fn needs_unescape(&self) -> bool {
        self.escaped || self.double_escaped
    }

    /// The word expands something, and only between the script's own quotes,
    /// so the commands of the script are written out.
    pub(super) fn holds_every_expansion(&self) -> bool {
        self.inside && !self.outside
    }
}
