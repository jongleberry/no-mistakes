use super::Prepared;
use sqlparser::{
    dialect::Dialect,
    tokenizer::{Token, TokenWithSpan, Tokenizer, TokenizerError},
};

pub fn tokenize_with_location(
    dialect: &dyn Dialect,
    sql: &str,
) -> Result<Vec<TokenWithSpan>, TokenizerError> {
    tokenize_located_with_unescape(dialect, sql, true)
}

pub(in crate::parse) fn tokenize_located_with_unescape(
    dialect: &dyn Dialect,
    sql: &str,
    unescape: bool,
) -> Result<Vec<TokenWithSpan>, TokenizerError> {
    let prepared = Prepared::new(sql);
    let mut tokens = match Tokenizer::new(dialect, prepared.sql())
        .with_unescape(unescape)
        .tokenize_with_location()
    {
        Ok(tokens) => tokens,
        Err(mut error) => {
            prepared.restore_error(&mut error);
            return Err(error);
        }
    };
    prepared.restore(&mut tokens);
    Ok(tokens)
}

pub fn tokenize(dialect: &dyn Dialect, sql: &str) -> Result<Vec<Token>, TokenizerError> {
    tokenize_with_unescape(dialect, sql, true)
}

pub fn tokenize_with_unescape(
    dialect: &dyn Dialect,
    sql: &str,
    unescape: bool,
) -> Result<Vec<Token>, TokenizerError> {
    Ok(tokenize_located_with_unescape(dialect, sql, unescape)?
        .into_iter()
        .map(|token| token.token)
        .collect())
}
