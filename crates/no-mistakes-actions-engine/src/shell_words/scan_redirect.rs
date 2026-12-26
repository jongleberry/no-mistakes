use super::redirect::{Read, RedirectReader, Redirects};
use super::Scan;

impl RedirectReader for Scan {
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
        self.finish_word();
    }
}

impl Scan {
    /// Consume an unquoted redirect operator that starts at `ch`.
    pub(super) fn redirect(
        &mut self,
        ch: char,
        chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    ) -> bool {
        let mut rest = chars.clone();
        match self.read_operator(ch, [rest.next(), rest.next()]) {
            Read::Other => false,
            // A here-document the mask left in place stays ordinary text.
            Read::Document => {
                self.push(ch);
                chars.next().into_iter().for_each(|next| self.push(next));
                true
            }
            Read::Operator(width) => {
                for _ in 1..width {
                    chars.next();
                }
                true
            }
        }
    }
}
