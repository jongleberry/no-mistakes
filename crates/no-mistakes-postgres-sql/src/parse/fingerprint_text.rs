use sqlparser::{
    dialect::PostgreSqlDialect,
    tokenizer::{Token, TokenWithSpan, Tokenizer},
};

pub(crate) fn canonical(
    tokens: &[TokenWithSpan],
    ignore_semicolons: bool,
) -> impl Iterator<Item = String> + '_ {
    tokens.iter().filter_map(move |token| match &token.token {
        Token::Whitespace(_) => None,
        Token::SemiColon if ignore_semicolons => None,
        Token::Word(word) if word.quote_style.is_none() => Some(word.value.to_ascii_lowercase()),
        token => Some(token.to_string()),
    })
}

pub fn from_source(sql: &str, ignore_semicolons: bool) -> Vec<String> {
    let mut parsed = Vec::new();
    let result =
        Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize_with_location_into_buf(&mut parsed);
    let tail = result.err().map(|_| {
        let offset = parsed
            .last()
            .and_then(|token| {
                let end = token.span.end;
                super::unicode::location_offset(sql, end.line, end.column)
            })
            .unwrap_or(0);
        sql[offset..].trim().to_owned()
    });
    canonical(&parsed, ignore_semicolons).chain(tail).collect()
}
