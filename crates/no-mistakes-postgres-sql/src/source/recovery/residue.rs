//! The tail of a block whose statement already has its diagnostic.
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

mod closers;
use closers::{keyword, Block, Closers};
mod opened;

/// The `IF`, `CASE` and `BEGIN` blocks failed statements left open.
#[derive(Default)]
pub(in crate::source) struct Residue {
    open: [usize; 3],
    closers: Option<Closers>,
}

impl Residue {
    /// Recover from the statement that failed at `start`, and count the blocks
    /// it left open if its `;` was already consumed.
    pub(in crate::source) fn recover(
        &mut self,
        parser: &mut Parser<'_>,
        start: usize,
        markers: &[sqlparser::tokenizer::Location],
    ) {
        if super::recover_failed(parser, start, markers) {
            self.failed(parser, start);
        }
    }

    /// A block with no closer ahead has no tail to step over.
    fn failed(&mut self, parser: &Parser<'_>, start: usize) {
        let opened = opened::opened(parser, start);
        if opened == [0; 3] {
            return;
        }
        // Failures only move forward, so the positions read for the first one
        // answer for every later one.
        let closers = self.closers.get_or_insert_with(|| Closers::read(parser));
        for (block, count) in opened.into_iter().enumerate() {
            self.open[block] += count;
            self.open[block] = self.open[block].min(closers.ahead(block, parser.index()));
        }
    }

    /// Step over one `END`, `ELSE`, `ELSIF … THEN` or `WHEN … THEN` that only
    /// belongs to a failed block. `END` can also be a COMMIT.
    pub(in crate::source) fn skip(&mut self, parser: &mut Parser<'_>) -> bool {
        if self.open == [0; 3] {
            return false;
        }
        let branches = self.open[Block::If as usize] + self.open[Block::Case as usize] > 0;
        let token = parser.peek_token().token;
        match keyword(&token) {
            // A transaction starts, so a later `END` commits it.
            Keyword::BEGIN | Keyword::START => {
                if !opened::starts_statement(&parser.peek_nth_token(1).token) {
                    self.open[Block::Begin as usize] = 0;
                }
                false
            }
            Keyword::END => self.close(parser),
            Keyword::ELSE if branches => {
                parser.next_token();
                true
            }
            Keyword::ELSEIF | Keyword::WHEN if branches => head(parser),
            _ if branches && is_elsif(&token) => head(parser),
            _ => false,
        }
    }

    fn close(&mut self, parser: &mut Parser<'_>) -> bool {
        let ends = |at| {
            matches!(
                parser.peek_nth_token(at).token,
                Token::SemiColon | Token::EOF
            )
        };
        let (block, words) = match keyword(&parser.peek_nth_token(1).token) {
            Keyword::IF if ends(2) => (Block::If, 2),
            Keyword::CASE if ends(2) => (Block::Case, 2),
            _ if ends(1) => (Block::Begin, 1),
            _ => return false,
        };
        if self.open[block as usize] == 0 {
            return false;
        }
        for _ in 0..words {
            parser.next_token();
        }
        self.open[block as usize] -= 1;
        true
    }
}

/// A branch head, read with the parser so its condition may hold any expression.
fn head(parser: &mut Parser<'_>) -> bool {
    parser
        .try_parse(|parser| {
            parser.next_token();
            parser.parse_expr()?;
            parser.expect_keyword(Keyword::THEN)
        })
        .is_ok()
}

fn is_elsif(token: &Token) -> bool {
    matches!(token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("elsif"))
}
