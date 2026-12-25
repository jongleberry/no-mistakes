//! Redirect operators: neither the operator, its file descriptor, nor its
//! operand is an argument, unless the operand is a substitution (see
//! `runs_a_command`). The operators are those of
//! `download_integrity::words`, whose scanner is tied to its own command type.
//! A tokenizer reads them by implementing [`RedirectReader`].

use crate::command_lex::heredoc;

/// State that decides whether `<` and `>` redirect, and what the next word is.
#[derive(Default)]
pub(crate) struct Redirects {
    /// The next word is the operand of an operator.
    operand: bool,
    /// Open parentheses of `(( ... ))` or `$(( ... ))`.
    arithmetic: usize,
    /// Open braces of `${ ... }` or `${{ ... }}`.
    braces: usize,
    /// Inside `[[ ... ]]`.
    test: bool,
}

/// What an unquoted character starts.
pub(crate) enum Read {
    /// Not a redirect.
    Other,
    /// A `<<` here-document operator, which the caller reads.
    Document,
    /// An operator of this many characters, whose operand comes next.
    Operator(usize),
}

pub(crate) trait RedirectReader {
    fn redirects(&mut self) -> &mut Redirects;
    /// The word read so far.
    fn current_word(&self) -> &str;
    /// Whether any of the current word was quoted or escaped.
    fn current_quoted(&self) -> bool;
    /// Forget the current word without keeping it as an argument.
    fn drop_word(&mut self);
    fn end_word(&mut self);

    /// Whether this operand stays an argument so that its command is read.
    fn keeps_operand(word: &str) -> bool {
        runs_a_command(word)
    }

    /// Read the operator that starts at `ch`, with the two characters after it.
    fn read_operator(&mut self, ch: char, ahead: [Option<char>; 2]) -> Read {
        if self.compares(ch, ahead[0]) || !matches!(ch, '<' | '>' | '&') {
            return Read::Other;
        }
        let text: Vec<u8> = [Some(ch), ahead[0], ahead[1]]
            .into_iter()
            .flatten()
            .map(|next| u8::try_from(next).unwrap_or(0))
            .collect();
        let width = match (ch, ahead[0], ahead[1]) {
            _ if heredoc::operator(&text, false) == Some(heredoc::Operator::HereString) => 3,
            _ if heredoc::operator(&text, false).is_some() => return Read::Document,
            ('&', Some('>'), Some('>')) => 3,
            ('&', Some('>'), _) | ('>', Some('>' | '&' | '|'), _) | ('<', Some('>' | '&'), _) => 2,
            // Process substitution is a word.
            ('<' | '>', Some('('), _) | ('&', ..) => return Read::Other,
            _ => 1,
        };
        if ch != '&' && self.holds_descriptor() {
            self.drop_word();
        } else {
            self.end_word();
        }
        self.redirects().operand = true;
        Read::Operator(width)
    }

    /// Track the constructs where `<` and `>` compare or are literal text, and
    /// report whether this one is inside them.
    fn compares(&mut self, ch: char, next: Option<char>) -> bool {
        let word = self.current_word();
        let dollar = word.ends_with('$');
        let starts_arithmetic = (word.is_empty() || dollar) && next == Some('(');
        let ends_test = word == "]]" && !self.current_quoted();
        let state = self.redirects();
        match ch {
            '(' if state.arithmetic > 0 || starts_arithmetic => state.arithmetic += 1,
            ')' => state.arithmetic = state.arithmetic.saturating_sub(1),
            '{' if dollar || state.braces > 0 => state.braces += 1,
            '}' => state.braces = state.braces.saturating_sub(1),
            '<' | '>' if ends_test => state.test = false,
            _ => {}
        }
        matches!(ch, '<' | '>' | '&') && (state.arithmetic > 0 || state.braces > 0 || state.test)
    }

    /// `2>file`: unquoted digits right before an operator name a descriptor.
    fn holds_descriptor(&self) -> bool {
        let word = self.current_word();
        !self.current_quoted() && !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit())
    }

    /// Whether the finished word is dropped as the operand of a redirect.
    fn is_redirect_operand(&mut self) -> bool {
        if !self.current_quoted() {
            match self.current_word() {
                "[[" => self.redirects().test = true,
                "]]" => self.redirects().test = false,
                _ => {}
            }
        }
        if !self.redirects().operand || Self::keeps_operand(self.current_word()) {
            self.redirects().operand = false;
            return false;
        }
        // `${{ runner.temp }}/log` is one operand that spans several words.
        let state = self.redirects();
        state.operand = state.braces > 0;
        true
    }

    /// An operator at the end of a command takes no word from the next one.
    fn end_redirect(&mut self) {
        self.redirects().operand = false;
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
