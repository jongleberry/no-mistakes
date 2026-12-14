use crate::idents::{ident_key, object_name_identity};
use crate::types::SqlTableSchemaEvent;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

// sqlparser has no AlterTableOperation for SET SCHEMA. Consume the existing
// statement tokens here so transaction projection sees the original ordinal.
pub(super) fn parse(
    code: &[&TokenWithSpan],
    ordinal: usize,
    body: bool,
) -> Option<SqlTableSchemaEvent> {
    if body || !super::word(code.first()?, "ALTER") || !super::word(code.get(1)?, "TABLE") {
        return None;
    }
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .with_tokens_with_locations(code[2..].iter().copied().cloned().collect());
    let if_exists = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
    let _ = parser.parse_keyword(Keyword::ONLY);
    let name = parser.parse_object_name(false).ok()?;
    parser
        .expect_keywords(&[Keyword::SET, Keyword::SCHEMA])
        .ok()?;
    let schema = parser.parse_identifier().ok()?;
    let _ = parser.consume_token(&Token::SemiColon);
    (parser.peek_token().token == Token::EOF).then(|| SqlTableSchemaEvent::SetSchema {
        if_exists,
        schema: ident_key(&schema),
        source_order: vec![ordinal],
        line: super::coordinates::start_line(code),
        position_column: super::coordinates::start_column(code),
        execution_position: None,
        search_path: None,
        relation_key: object_name_identity(&name),
    })
}

pub(super) fn queue_kind(kind: &'static str, foreign: bool) -> &'static str {
    if !foreign {
        return kind;
    }
    match kind {
        "CREATE" => "CREATE_FOREIGN",
        "ALTER" => "ALTER_FOREIGN",
        _ => "DROP_FOREIGN",
    }
}
