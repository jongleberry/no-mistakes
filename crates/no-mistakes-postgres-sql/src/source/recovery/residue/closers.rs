//! Where the file closes the blocks a failed statement left open.
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

#[derive(Clone, Copy)]
pub(super) enum Block {
    If,
    Case,
    Begin,
}

/// Token positions of every `END` that follows a `;`, by the block it closes.
pub(super) struct Closers([Vec<usize>; 3]);

impl Closers {
    pub(super) fn read(parser: &Parser<'_>) -> Self {
        let tokens = significant(parser, 0, usize::MAX);
        let mut closers: [Vec<usize>; 3] = Default::default();
        for (at, window) in tokens.windows(2).enumerate() {
            if window[0].1 != Token::SemiColon || keyword(&window[1].1) != Keyword::END {
                continue;
            }
            let index = window[1].0;
            // A closer ends at a `;`, as `Residue::close` reads it.
            let ends = |offset| {
                tokens
                    .get(at + offset)
                    .is_none_or(|(_, token)| *token == Token::SemiColon)
            };
            match tokens.get(at + 2).map(|(_, token)| keyword(token)) {
                Some(Keyword::IF) if ends(3) => closers[Block::If as usize].push(index),
                Some(Keyword::CASE) if ends(3) => closers[Block::Case as usize].push(index),
                _ if ends(2) => closers[Block::Begin as usize].push(index),
                _ => {}
            }
        }
        Self(closers)
    }

    /// How many closers of `block` come at or after `index`.
    pub(super) fn ahead(&self, block: usize, index: usize) -> usize {
        let closers = &self.0[block];
        closers.len() - closers.partition_point(|&at| at < index)
    }
}

/// The tokens in `start..end` that are not whitespace or comments.
pub(super) fn significant(parser: &Parser<'_>, start: usize, end: usize) -> Vec<(usize, Token)> {
    (start..end)
        .map(|index| (index, parser.token_at(index).token.clone()))
        .take_while(|(_, token)| *token != Token::EOF)
        .filter(|(_, token)| !matches!(token, Token::Whitespace(_)))
        .collect()
}

/// The keyword of an unquoted word; `NoKeyword` for anything else.
pub(super) fn keyword(token: &Token) -> Keyword {
    match token {
        Token::Word(word) if word.quote_style.is_none() => word.keyword,
        _ => Keyword::NoKeyword,
    }
}
