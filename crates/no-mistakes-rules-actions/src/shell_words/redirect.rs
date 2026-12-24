//! Redirect operators: neither the operator, its file descriptor, nor its
//! operand is an argument, unless the operand is a substitution (see
//! `runs_a_command`). The operators are those of
//! `download_integrity::words`, whose scanner is tied to its own command type.

use super::Scan;
use crate::command_lex::heredoc;
use std::iter::Peekable;
use std::str::Chars;

/// State that decides whether `<` and `>` redirect, and what the next word is.
#[derive(Default)]
pub(super) struct Redirects {
    /// The next word is the operand of an operator.
    operand: bool,
    /// Open parentheses of `(( ... ))` or `$(( ... ))`.
    arithmetic: usize,
    /// Open braces of `${ ... }` or `${{ ... }}`.
    braces: usize,
    /// Inside `[[ ... ]]`.
    test: bool,
}

impl Scan {
    /// Consume an unquoted redirect operator that starts at `ch`.
    pub(super) fn redirect(&mut self, ch: char, chars: &mut Peekable<Chars<'_>>) -> bool {
        if self.compares(ch, chars) || !matches!(ch, '<' | '>' | '&') {
            return false;
        }
        let ahead: Vec<char> = chars.clone().take(2).collect();
        let text: Vec<u8> = std::iter::once(&ch)
            .chain(&ahead)
            .map(|next| u8::try_from(*next).unwrap_or(0))
            .collect();
        let width = match (ch, ahead.first(), ahead.get(1)) {
            _ if heredoc::operator(&text, false) == Some(heredoc::Operator::HereString) => 3,
            // A here-document the mask left in place stays ordinary text.
            _ if heredoc::operator(&text, false).is_some() => {
                self.push(ch);
                chars.next().into_iter().for_each(|next| self.push(next));
                return true;
            }
            ('&', Some('>'), Some('>')) => 3,
            ('&', Some('>'), _) | ('>', Some('>' | '&' | '|'), _) | ('<', Some('>' | '&'), _) => 2,
            // Process substitution is a word.
            ('<' | '>', Some('('), _) | ('&', ..) => return false,
            _ => 1,
        };
        if ch != '&' && self.holds_descriptor() {
            self.clear_word();
        } else {
            self.finish_word();
        }
        for _ in 1..width {
            chars.next();
        }
        self.redirects.operand = true;
        true
    }

    /// Track the constructs where `<` and `>` compare or are literal text, and
    /// report whether this one is inside them.
    fn compares(&mut self, ch: char, chars: &mut Peekable<Chars<'_>>) -> bool {
        let dollar = self.word.ends_with('$');
        match ch {
            '(' if self.redirects.arithmetic > 0 => self.redirects.arithmetic += 1,
            '(' if (self.word.is_empty() || dollar) && chars.peek() == Some(&'(') => {
                self.redirects.arithmetic = 2;
                // The caller pushes the other parenthesis of the pair.
                chars.next().into_iter().for_each(|next| self.push(next));
            }
            ')' => self.redirects.arithmetic = self.redirects.arithmetic.saturating_sub(1),
            '{' if dollar || self.redirects.braces > 0 => self.redirects.braces += 1,
            '}' => self.redirects.braces = self.redirects.braces.saturating_sub(1),
            '<' | '>' if self.word == "]]" && !self.word_quoted => self.redirects.test = false,
            _ => {}
        }
        matches!(ch, '<' | '>' | '&')
            && (self.redirects.arithmetic > 0 || self.redirects.braces > 0 || self.redirects.test)
    }

    /// `2>file`: unquoted digits right before an operator name a descriptor.
    fn holds_descriptor(&self) -> bool {
        !self.word_quoted
            && !self.word.is_empty()
            && self.word.bytes().all(|byte| byte.is_ascii_digit())
    }

    /// Whether the finished word is dropped as the operand of a redirect.
    pub(super) fn is_redirect_operand(&mut self) -> bool {
        if !self.word_quoted {
            match self.word.as_str() {
                "[[" => self.redirects.test = true,
                "]]" => self.redirects.test = false,
                _ => {}
            }
        }
        if !self.redirects.operand || runs_a_command(&self.word) {
            self.redirects.operand = false;
            return false;
        }
        // `${{ runner.temp }}/log` is one operand that spans several words.
        self.redirects.operand = self.redirects.braces > 0;
        true
    }

    /// An operator at the end of a command takes no word from the next one.
    pub(super) fn end_redirect(&mut self) {
        self.redirects.operand = false;
    }
}

/// An operand that is a process or command substitution stays as written. A
/// command substitution is kept as an argument, so a rule that searches the
/// words still reads the command inside it, as in `<<<"$(gh run view)"`. A
/// process substitution is not parsed as one: its words stay arguments, so
/// `> >(tee v.log)` leaves `v.log)` as one, and what follows a `;`, `|` or `&`
/// inside it starts a command of its own.
fn runs_a_command(word: &str) -> bool {
    word.starts_with("<(")
        || word.starts_with(">(")
        || word.contains('`')
        || word
            .match_indices("$(")
            .any(|(at, _)| !word[at..].starts_with("$(("))
}
