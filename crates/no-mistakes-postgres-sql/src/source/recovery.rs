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

/// Recover from a parse error, keeping the statement after a consumed `;`.
pub(super) fn recover_failed(
    parser: &mut Parser<'_>,
    start: usize,
    markers: &[sqlparser::tokenizer::Location],
) {
    if !consumed_delimiter(parser, start, markers) {
        recover(parser, markers);
    }
}

/// Whether the statement that began at `start` already consumed its own `;`.
/// An empty select list or a `partition` alias lets the parser read that far
/// before it fails; skipping on would then drop the next statement.
pub(super) fn consumed_delimiter(
    parser: &Parser<'_>,
    start: usize,
    markers: &[sqlparser::tokenizer::Location],
) -> bool {
    let failed: Vec<_> = (start..parser.index())
        .map(|index| parser.token_at(index).clone())
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    let ended = failed.last().is_some_and(|last| is_boundary(last, markers));
    let reads_further =
        |at| is_empty_select(&failed[at..]) || keyword(&failed, at) == Keyword::PARTITION;
    ended && (0..failed.len()).any(reads_further)
}

fn is_boundary(token: &TokenWithSpan, markers: &[sqlparser::tokenizer::Location]) -> bool {
    token.token == Token::SemiColon && markers.binary_search(&token.span.start).is_err()
}

/// The keyword of an unquoted word; `NoKeyword` for anything else.
fn keyword(tokens: &[TokenWithSpan], at: usize) -> Keyword {
    match tokens.get(at).map(|token| &token.token) {
        Some(Token::Word(word)) if word.quote_style.is_none() => word.keyword,
        _ => Keyword::NoKeyword,
    }
}

/// Whether `tokens` starts a `SELECT` whose list is empty, as the parser reads it.
fn is_empty_select(tokens: &[TokenWithSpan]) -> bool {
    if keyword(tokens, 0) != Keyword::SELECT {
        return false;
    }
    let mut at = 1 + usize::from(matches!(
        keyword(tokens, 1),
        Keyword::ALL | Keyword::DISTINCT
    ));
    if keyword(tokens, 1) == Keyword::DISTINCT && keyword(tokens, 2) == Keyword::ON {
        // `DISTINCT ON (...)`: the list starts after the matching `)`.
        let mut depth = 0usize;
        for (index, token) in tokens.iter().enumerate().skip(at + 1) {
            match token.token {
                Token::LParen => depth += 1,
                Token::RParen => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth == 0 {
                at = index + 1;
                break;
            }
        }
    }
    matches!(
        tokens.get(at).map(|token| &token.token),
        Some(Token::SemiColon | Token::RParen)
    ) || matches!(
        keyword(tokens, at),
        Keyword::INTO
            | Keyword::FROM
            | Keyword::WHERE
            | Keyword::GROUP
            | Keyword::HAVING
            | Keyword::WINDOW
            | Keyword::ORDER
            | Keyword::LIMIT
            | Keyword::OFFSET
            | Keyword::FETCH
            | Keyword::FOR
            | Keyword::UNION
            | Keyword::INTERSECT
            | Keyword::EXCEPT
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2, nm_shard_postgres_source)))]
mod tests;
