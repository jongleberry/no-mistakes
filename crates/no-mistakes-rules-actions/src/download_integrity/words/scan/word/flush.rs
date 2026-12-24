use super::super::super::Word;
use super::super::Scan;

impl Scan<'_> {
    pub(in super::super) fn flush_word(&mut self) {
        let quoted = std::mem::take(&mut self.word_quoted);
        if self.redirect_operand && (quoted || !self.word.is_empty()) {
            self.redirect_operand = false;
            self.discard_word();
            return;
        }
        let expansion_may_split = std::mem::take(&mut self.word_expansion_may_split);
        let quoted_expansion = self.word_quoted_expansion.take();
        let bare_expansion = self.word_bare_expansion.take();
        let parameter_expansions = std::mem::take(&mut self.word_parameter_expansions);
        let inner_quoting = std::mem::take(&mut self.word_quotes);
        // A pattern word is kept only for what it expands.
        let pattern = self.in_pattern();
        if pattern && !self.word.contains(['$', '`']) {
            self.word.clear();
        } else if quoted || !self.word.is_empty() {
            self.current.words.push(Word {
                text: std::mem::take(&mut self.word),
                line: self.word_line,
                expansion_may_split,
                quoted_expansion,
                bare_expansion,
                parameter_expansions,
                header: pattern,
                quotes: inner_quoting,
            });
            if !quoted && !pattern {
                self.mark_header();
                self.track_case();
            }
        }
    }

    pub(in super::super) fn discard_word(&mut self) {
        self.word.clear();
        self.word_expansion_may_split = false;
        self.word_quoted_expansion = None;
        self.word_bare_expansion = None;
        self.word_parameter_expansions.clear();
        self.word_quotes = Default::default();
    }
}
