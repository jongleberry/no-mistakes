//! Redirects, read by the shared reader so their words are not arguments.

use super::Tok;
use crate::shell_words::redirect::{Read, RedirectReader, Redirects};

impl Tok<'_> {
    pub(super) fn redirect(&mut self) -> bool {
        let ahead = [1, 2].map(|at| self.chars.get(self.index + at).copied());
        let Read::Operator(width) = self.read_operator(self.ch(), ahead) else {
            // `skip_heredoc` reads a here-document.
            return false;
        };
        self.index += width;
        true
    }
}

impl RedirectReader for Tok<'_> {
    fn redirects(&mut self) -> &mut Redirects {
        &mut self.redirects
    }

    fn current_word(&self) -> &str {
        &self.word
    }

    fn current_quoted(&self) -> bool {
        self.word_quoted
    }

    fn drop_word(&mut self) {
        self.clear_word();
    }

    fn end_word(&mut self) {
        self.flush_word();
    }

    /// `absorb` already reads the commands inside a substitution operand.
    fn keeps_operand(_: &str) -> bool {
        false
    }
}
