use sqlparser::{
    dialect::PostgreSqlDialect,
    keywords::Keyword,
    parser::Parser,
    tokenizer::{Token, TokenWithSpan},
};

/// sqlparser accepts a single MERGE source factor. Parenthesize a joined
/// source on the parser copy, letting its join grammar consume each join ON.
pub(super) fn normalize(tokens: &mut Vec<TokenWithSpan>) {
    if !tokens
        .iter()
        .any(|t| matches!(&t.token, Token::Word(w) if w.keyword == Keyword::MERGE))
    {
        return;
    }
    let mut ranges = Vec::new();
    let mut start = 0;
    for statement in tokens.split_inclusive(|t| t.token == Token::SemiColon) {
        if let Some((left, right)) = joined_source(statement) {
            ranges.push((start + left, start + right));
        }
        start += statement.len();
    }
    for (left, right) in ranges.into_iter().rev() {
        tokens.insert(
            right,
            TokenWithSpan::new(Token::RParen, tokens[right - 1].span),
        );
        tokens.insert(left, TokenWithSpan::new(Token::LParen, tokens[left].span));
    }
}

fn joined_source(tokens: &[TokenWithSpan]) -> Option<(usize, usize)> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.to_vec());
    parser.expect_keyword_is(Keyword::MERGE).ok()?;
    let _ = parser.parse_keyword(Keyword::INTO);
    parser.parse_table_factor().ok()?;
    parser.expect_keyword_is(Keyword::USING).ok()?;
    let left = parser.index();
    let source = parser.parse_table_and_joins().ok()?;
    (!source.joins.is_empty() && parser.peek_keyword(Keyword::ON)).then_some((left, parser.index()))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
