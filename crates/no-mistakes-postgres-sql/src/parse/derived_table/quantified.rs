use sqlparser::{
    dialect::PostgreSqlDialect,
    keywords::Keyword,
    parser::Parser,
    tokenizer::{Token, TokenWithSpan},
};

/// sqlparser treats VALUES after a quantifier as a function. Give its
/// expression parser a nested query, preserving every row and source span.
pub(super) fn normalize(tokens: &mut Vec<TokenWithSpan>) {
    let mut opens = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if !matches!(&token.token, Token::Word(w) if w.quote_style.is_none()
            && matches!(w.keyword, Keyword::ANY | Keyword::ALL | Keyword::SOME))
        {
            continue;
        }
        // UNION ALL (VALUES ...) is a set operation, not a comparison.
        let operator = tokens[..at]
            .iter()
            .rev()
            .find(|t| !matches!(t.token, Token::Whitespace(_)));
        if !matches!(
            operator.map(|t| &t.token),
            Some(Token::Eq | Token::Neq | Token::Lt | Token::LtEq | Token::Gt | Token::GtEq)
        ) {
            continue;
        }
        let mut next =
            (at + 1..tokens.len()).filter(|&i| !matches!(tokens[i].token, Token::Whitespace(_)));
        let Some(open) = next.next() else { continue };
        if tokens[open].token != Token::LParen
            || !matches!(next.next().map(|i| &tokens[i].token), Some(Token::Word(w)) if w.keyword == Keyword::VALUES && w.quote_style.is_none())
        {
            continue;
        }
        opens.push(open);
    }
    if opens.is_empty() {
        return;
    }
    // Validate on close. A parent's slice then contains the normalized
    // children, and inserting inside it cannot move its opening token.
    let mut opens = opens.into_iter().peekable();
    let mut pending = Vec::new();
    let mut output = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.drain(..).enumerate() {
        match token.token {
            Token::LParen => pending.push(opens.next_if_eq(&index).map(|_| output.len())),
            Token::RParen => {
                if let Some(Some(open)) = pending.pop() {
                    output.push(token);
                    wrap_query(&mut output, open);
                    continue;
                }
            }
            Token::SemiColon => pending.clear(),
            _ => {}
        }
        output.push(token);
    }
    *tokens = output;
}

fn wrap_query(output: &mut Vec<TokenWithSpan>, open: usize) {
    let mut parser =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(output[open..].to_vec());
    if parser.parse_parenthesized(Parser::parse_query).is_err() {
        return;
    }
    let span = output[open].span;
    let insert_at = open + 1;
    output.splice(
        insert_at..insert_at,
        [
            Token::make_keyword("SELECT"),
            Token::Mul,
            Token::make_keyword("FROM"),
            Token::LParen,
        ]
        .map(|t| TokenWithSpan::new(t, span)),
    );
    output.push(output[output.len() - 1].clone());
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
