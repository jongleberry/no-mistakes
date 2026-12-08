use sqlparser::tokenizer::TokenWithSpan;

/// Lexical tokens of `sql`, including comments, before syntax rewrites that
/// drop comments (while keeping `COPY FROM STDIN` payload normalization and
/// retaining a valid lexical prefix when a later token fails).
pub fn source_tokens_with_location(sql: &str) -> Vec<TokenWithSpan> {
    super::lex_postgres_tokens(sql).0
}
