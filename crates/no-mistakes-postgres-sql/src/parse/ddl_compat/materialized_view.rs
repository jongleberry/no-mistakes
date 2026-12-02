use sqlparser::ast::{CreateView, Spanned};
use sqlparser::tokenizer::{Token, TokenWithSpan};

use super::word;

// sqlparser has no data-clause field on CreateView. Drop the suffix from
// parser input only, leaving the located source tokens available to policies.
pub(super) fn suffix_start(chunk: &[TokenWithSpan]) -> Option<usize> {
    let mut code = chunk.iter().filter(|token| is_code(token));
    let first = code.next()?;
    let create = if word(first, "EXPLAIN") {
        code.find(|token| word(token, "CREATE"))?
    } else {
        first
    };
    if word(create, "CREATE")
        && code.next().is_some_and(|token| word(token, "MATERIALIZED"))
        && code.next().is_some_and(|token| word(token, "VIEW"))
    {
        return data_clause(chunk).map(|(start, _)| start);
    }
    None
}

pub(crate) fn without_data(view: &CreateView, tokens: &[TokenWithSpan]) -> bool {
    let at = view.name.span().start;
    let start = tokens.partition_point(|token| token.span.start < at);
    let tail = &tokens[start..];
    let end = tail
        .iter()
        .position(|token| token.token == Token::SemiColon)
        .unwrap_or(tail.len());
    data_clause(&tail[..end]).is_some_and(|(_, data)| !data)
}

fn data_clause(tokens: &[TokenWithSpan]) -> Option<(usize, bool)> {
    let mut code = tokens
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, token)| is_code(token));
    if !word(code.next()?.1, "DATA") {
        return None;
    }
    let previous = code.next()?;
    let data = !word(previous.1, "NO");
    let (start, token) = if data { previous } else { code.next()? };
    word(token, "WITH").then_some((start, data))
}

fn is_code(token: &TokenWithSpan) -> bool {
    !matches!(
        token.token,
        Token::Whitespace(_) | Token::SemiColon | Token::EOF
    )
}
