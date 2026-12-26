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
    // A statement can contain several MERGEs, including inside CTEs.
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.clone());
    while parser.peek_token_ref().token != Token::EOF {
        if parser.parse_keyword(Keyword::MERGE) {
            if let Ok(Some(range)) = parser.try_parse(joined_source) {
                ranges.push(range);
            }
        } else {
            parser.next_token();
        }
    }
    for (left, right) in ranges.into_iter().rev() {
        tokens.insert(
            right,
            TokenWithSpan::new(Token::RParen, tokens[right - 1].span),
        );
        tokens.insert(left, TokenWithSpan::new(Token::LParen, tokens[left].span));
    }
}

fn joined_source(
    parser: &mut Parser<'_>,
) -> Result<Option<(usize, usize)>, sqlparser::parser::ParserError> {
    let _ = parser.parse_keyword(Keyword::INTO);
    parser.parse_table_factor()?;
    parser.expect_keyword_is(Keyword::USING)?;
    let left = parser.index();
    let source = parser.parse_table_and_joins()?;
    Ok(
        (!source.joins.is_empty() && parser.peek_keyword(Keyword::ON))
            .then_some((left, parser.index())),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
