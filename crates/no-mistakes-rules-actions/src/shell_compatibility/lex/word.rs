use super::Lexer;
use std::ops::Range;

mod array;

#[derive(Clone, Copy)]
pub(in super::super) struct ArrayRef<'a> {
    pub name: &'a str,
    pub line: usize,
    pub offset: usize,
}

pub(in super::super) struct Word<'a> {
    pub raw: &'a str,
    pub line: usize,
    pub refs: Vec<ArrayRef<'a>>,
    pub comment_ranges: Vec<Range<usize>>,
    pub array_literal: Option<bool>,
    pub array_dynamic: bool,
    pub array_copies: Vec<&'a str>,
    pub array_items: Option<Vec<&'a str>>,
    pub redirect: bool,
    pub dynamic: bool,
}

impl<'a> Word<'a> {
    pub(super) fn new(raw: &'a str, line: usize) -> Self {
        Self {
            raw,
            line,
            refs: Vec::new(),
            comment_ranges: Vec::new(),
            array_literal: None,
            array_dynamic: false,
            array_copies: Vec::new(),
            array_items: None,
            redirect: false,
            dynamic: false,
        }
    }
}

impl<'a> Lexer<'a> {
    pub(super) fn word(&mut self) -> Word<'a> {
        let start = self.offset;
        let mut word = Word::new("", self.line);
        let mut double_quoted = false;
        while let Some(byte) = self.current() {
            if !double_quoted && is_boundary(byte) {
                let prefix = &self.source[start..self.offset];
                if byte == b'(' && prefix.ends_with('=') && assignment(prefix).is_some() {
                    self.advance();
                    word.array_literal = Some(self.array_elements(&mut word, start));
                }
                break;
            }
            match byte {
                b'\\' => self.escape(),
                b'\'' if !double_quoted => {
                    self.advance();
                    self.skip_group(b'\'');
                }
                b'"' => {
                    double_quoted = !double_quoted;
                    self.advance();
                }
                b'$' if !double_quoted && self.take("$'") => self.skip_ansi_quote(),
                b'$' => self.expansion(&mut word, start, double_quoted),
                b'`' => {
                    word.dynamic |= !double_quoted;
                    self.advance();
                    self.skip_group(b'`');
                }
                b'*' | b'?' | b'[' if !double_quoted => {
                    word.dynamic = true;
                    self.advance();
                }
                _ => self.advance(),
            }
        }
        word.raw = &self.source[start..self.offset];
        word
    }

    fn skip_ansi_quote(&mut self) {
        while let Some(byte) = self.current() {
            match byte {
                b'\\' => self.escape(),
                b'\'' => {
                    self.advance();
                    break;
                }
                _ => self.advance(),
            }
        }
    }

    // A double-quoted expansion is one word unless it splices `$@`, `${name[@]}` or `${!prefix@}`.
    fn expansion(&mut self, word: &mut Word<'a>, word_start: usize, double_quoted: bool) {
        let offset = self.offset - word_start;
        word.dynamic |= !double_quoted || self.rest().starts_with("$@");
        if let Some(end) = self.take_expansion_start() {
            let start = self.offset;
            let line = self.line;
            if end == b')' {
                self.skip_substitution();
            } else if self.skip_group(end) && double_quoted {
                let body = &self.source[start..self.offset - 1];
                word.dynamic |= body.starts_with('@')
                    || body.contains("[@]")
                    || (body.starts_with('!') && body.ends_with('@'));
                if let Some(name) = body
                    .strip_suffix("[@]")
                    .or_else(|| body.strip_suffix("[*]"))
                {
                    if identifier(name) {
                        word.refs.push(ArrayRef { name, line, offset });
                    }
                }
            }
        } else {
            self.advance();
        }
    }
}

fn is_boundary(byte: u8) -> bool {
    byte.is_ascii_whitespace() || matches!(byte, b'(' | b')' | b';' | b'|' | b'&' | b'<' | b'>')
}

pub(in super::super) fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|first| first == b'_' || first.is_ascii_alphabetic())
        && bytes.all(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
}

pub(in super::super) fn assignment(word: &str) -> Option<(&str, bool)> {
    let (lhs, _) = word.split_once('=')?;
    let append = lhs.ends_with('+');
    let name = lhs.strip_suffix('+').unwrap_or(lhs);
    identifier(name).then_some((name, append))
}
