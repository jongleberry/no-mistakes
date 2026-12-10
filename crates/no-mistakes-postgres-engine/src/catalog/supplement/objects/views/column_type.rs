use no_mistakes_postgres_sql::schema_state::format_function_type;
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser, tokenizer::Token};

pub(super) fn equivalent(proven: &str, observed: &str) -> bool {
    super::super::super::columns::equivalent_type(proven, observed)
        || catalog_display_type(proven).as_deref() == Some(observed)
        || catalog_display_type(observed).as_deref() == Some(proven)
}

fn catalog_display_type(rendered: &str) -> Option<String> {
    // Function type formatting drops modifiers, so use it only on unmodified types.
    if !rendered.starts_with("pg_catalog.") || rendered.contains('(') {
        return None;
    }
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(rendered)
        .ok()?;
    let data_type = parser.parse_data_type().ok()?;
    (parser.peek_token().token == Token::EOF).then(|| format_function_type(&data_type))
}
