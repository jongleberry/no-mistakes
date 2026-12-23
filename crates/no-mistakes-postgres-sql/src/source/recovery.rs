use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod residue;
pub(super) use residue::Residue;

pub(super) fn recover(parser: &mut Parser<'_>, markers: &[sqlparser::tokenizer::Location]) {
    loop {
        let token = parser.peek_token();
        if is_boundary(&token, markers) || token.token == Token::EOF {
            break;
        }
        // Synthetic conflict delimiters belong to this failed statement, not
        // to the next ordinal. Only an original semicolon ends recovery.
        parser.next_token();
    }
}

/// Recover from a parse error. A parser that already consumed the failed
/// statement's `;` steps back onto it, so the next statement is still read.
/// Returns whether it did.
pub(super) fn recover_failed(
    parser: &mut Parser<'_>,
    start: usize,
    markers: &[sqlparser::tokenizer::Location],
) -> bool {
    let consumed = rewind_to_delimiter(parser, start, markers);
    if !consumed {
        recover(parser, markers);
    }
    consumed
}

/// Step back onto the `;` if it is the last token the failed parse consumed.
/// A `;` the parser read past, inside a block, is not that statement's own.
pub(super) fn rewind_to_delimiter(
    parser: &mut Parser<'_>,
    start: usize,
    markers: &[sqlparser::tokenizer::Location],
) -> bool {
    let Some(last) = (start..parser.index())
        .rev()
        .find(|&at| !matches!(parser.token_at(at).token, Token::Whitespace(_)))
    else {
        return false;
    };
    if !is_boundary(parser.token_at(last), markers) {
        return false;
    }
    while parser.index() > last {
        parser.prev_token();
    }
    true
}

fn is_boundary(token: &TokenWithSpan, markers: &[sqlparser::tokenizer::Location]) -> bool {
    token.token == Token::SemiColon && markers.binary_search(&token.span.start).is_err()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2, nm_shard_postgres_source)))]
mod tests;
