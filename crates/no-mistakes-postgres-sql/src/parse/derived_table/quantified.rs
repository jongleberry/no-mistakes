use sqlparser::{
    dialect::PostgreSqlDialect,
    keywords::Keyword,
    parser::Parser,
    tokenizer::{Token, TokenWithSpan},
};

/// sqlparser treats VALUES after a quantifier as a function. Give its
/// expression parser a nested query, preserving every row and source span.
pub(super) fn normalize(tokens: &mut Vec<TokenWithSpan>) {
    let mut wraps = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        if !matches!(&token.token, Token::Word(w) if w.quote_style.is_none()
            && matches!(w.keyword, Keyword::ANY | Keyword::ALL | Keyword::SOME))
        {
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
        let mut parser = Parser::new(&PostgreSqlDialect {})
            .with_tokens_with_locations(tokens[at + 1..].to_vec());
        if parser.parse_parenthesized(Parser::parse_query).is_ok() {
            wraps.push((open, true));
            wraps.push((at + parser.index(), false));
        }
    }
    if wraps.is_empty() {
        return;
    }
    wraps.sort_unstable();
    let mut wraps = wraps.into_iter().peekable();
    let mut output = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.drain(..).enumerate() {
        let marker = wraps.next_if(|&(at, _)| at == index);
        if marker == Some((index, true)) {
            let span = token.span;
            output.push(token);
            output.extend(
                [
                    Token::make_keyword("SELECT"),
                    Token::Mul,
                    Token::make_keyword("FROM"),
                    Token::LParen,
                ]
                .map(|t| TokenWithSpan::new(t, span)),
            );
        } else {
            if marker.is_some() {
                output.push(token.clone());
            }
            output.push(token);
        }
    }
    *tokens = output;
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
