//! Where blocks open in a failed statement, and where the file closes them.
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
            match tokens.get(at + 2).map(|(_, token)| keyword(token)) {
                Some(Keyword::IF) => closers[Block::If as usize].push(index),
                Some(Keyword::CASE) => closers[Block::Case as usize].push(index),
                // A bare `END` closes a `BEGIN` or a `CASE`.
                _ => {
                    closers[Block::Case as usize].push(index);
                    closers[Block::Begin as usize].push(index);
                }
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

/// How many blocks of each kind are still open where the parser stopped.
pub(super) fn opened(parser: &Parser<'_>, start: usize) -> [usize; 3] {
    let mut open = [0usize; 3];
    let mut previous = None;
    let tokens = significant(parser, start, parser.index());
    // Only a routine, a trigger or `WHILE` holds `BEGIN` further on; elsewhere
    // the word is a name.
    let holds_body = tokens
        .first()
        .is_some_and(|(_, token)| matches!(keyword(token), Keyword::CREATE | Keyword::WHILE));
    for (_, token) in tokens {
        let leads = matches!(previous, None | Some(Token::SemiColon))
            || matches!(
                previous.as_ref().map(keyword),
                Some(Keyword::THEN | Keyword::ELSE | Keyword::BEGIN)
            );
        let block = match keyword(&token) {
            Keyword::BEGIN if leads || holds_body => Some(Block::Begin),
            Keyword::IF if leads => Some(Block::If),
            Keyword::CASE if leads => Some(Block::Case),
            _ => None,
        };
        if let Some(block) = block {
            open[block as usize] += 1;
        }
        previous = Some(token);
    }
    open
}

/// The tokens in `start..end` that are not whitespace or comments.
fn significant(parser: &Parser<'_>, start: usize, end: usize) -> Vec<(usize, Token)> {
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
