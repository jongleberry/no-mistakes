use std::{borrow::Cow, ops::Range};

/// The quotes a word written in `"…"` hands on to a shell that runs it, and
/// where the word's expansions sit among them.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ScriptQuotes {
    /// A `\"` was kept.
    escaped: bool,
    decoded: bool,
    /// Double-quoted byte spans in `Word::text` that still hold `\"`, `\\`,
    /// `\$`, or `` \` `` kept by the tree reader.
    double_escape_spans: Vec<Range<usize>>,
    double: bool,
    single: bool,
    /// An expansion between the script's own double quotes.
    inside: bool,
    outside: bool,
    /// Bytes from unquoted command substitutions and possibly empty special
    /// parameters outside the named parameter spans.
    pub(super) substitution_bytes: usize,
    /// Empty quotes preserve an argument even when adjacent expansions vanish.
    pub(super) empty_fragment: bool,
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

    pub(super) fn record_double_escape_span(&mut self, span: Range<usize>) {
        self.double_escape_spans.push(span);
    }

    /// Path consumers use argv directly, including for cd and launcher flags.
    /// Keep quote provenance for -c without decoding the same bytes twice.
    pub(super) fn decode_argument(&mut self, text: &mut String) {
        if let Cow::Owned(decoded) = self.unescape(text) {
            *text = decoded;
            self.double_escape_spans.clear();
            self.decoded = true;
        }
    }

    pub(super) fn unescape<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if !self.double_escape_spans.is_empty() {
            let mut out = String::with_capacity(text.len());
            let mut at = 0;
            for span in &self.double_escape_spans {
                out.push_str(&text[at..span.start]);
                let chars: Vec<char> = text[span.start..span.end].chars().collect();
                out.push_str(&super::shell_syntax::unescape_quoted(&chars));
                at = span.end;
            }
            out.push_str(&text[at..]);
            return Cow::Owned(out);
        }
        if self.decoded || !self.escaped {
            return Cow::Borrowed(text);
        }
        let chars: Vec<char> = text.chars().collect();
        Cow::Owned(super::shell_syntax::unescape_quoted(&chars))
    }

    /// The word expands something, and only between the script's own quotes,
    /// so the commands of the script are written out.
    pub(super) fn holds_every_expansion(&self) -> bool {
        self.inside && !self.outside
    }
}
