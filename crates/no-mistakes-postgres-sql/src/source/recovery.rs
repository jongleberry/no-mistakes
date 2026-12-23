use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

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

/// Recover from a parse error. After an empty select list the error can consume
/// the statement's own `;`; skipping on would then drop the next statement.
pub(super) fn recover_failed(
    parser: &mut Parser<'_>,
    start: usize,
    markers: &[sqlparser::tokenizer::Location],
) {
    let failed: Vec<_> = (start..parser.index())
        .map(|index| parser.token_at(index).clone())
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    let ended = failed.last().is_some_and(|last| is_boundary(last, markers));
    if !(ended && failed.windows(2).any(is_empty_select)) {
        recover(parser, markers);
    }
}

fn is_boundary(token: &TokenWithSpan, markers: &[sqlparser::tokenizer::Location]) -> bool {
    token.token == Token::SemiColon && markers.binary_search(&token.span.start).is_err()
}

fn is_empty_select(pair: &[TokenWithSpan]) -> bool {
    matches!(
        (&pair[0].token, &pair[1].token),
        (Token::Word(select), Token::Word(clause))
            if select.keyword == Keyword::SELECT && clause.keyword == Keyword::FROM
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2, nm_shard_postgres_source)))]
mod tests;
