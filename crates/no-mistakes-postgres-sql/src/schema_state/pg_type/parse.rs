use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

/// Parse a standalone PostgreSQL type spelling and format it with migration replay's formatter.
pub fn canonical_pg_type_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let dialect = PostgreSqlDialect {};
    let mut parser = Parser::new(&dialect).try_with_sql(trimmed).ok()?;
    let data_type = parser.parse_data_type().ok()?;
    parser.expect_token(&Token::EOF).ok()?;
    Some(super::format_pg_type(&data_type))
}
