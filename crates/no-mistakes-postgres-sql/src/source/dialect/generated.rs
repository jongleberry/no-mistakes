use super::{Dialect, Keyword, Parser, ParserError, PostgreSqlDialect, Precedence, Token, TypeId};
use sqlparser::ast::{ColumnOption, GeneratedAs, GeneratedExpressionMode};
use sqlparser::dialect::BindPlaceholderStyle;
use sqlparser::tokenizer::TokenWithSpan;

#[derive(Debug)]
struct PostgresGeneratedDialect;

pub(crate) fn dialect_for(tokens: &[TokenWithSpan]) -> &'static dyn Dialect {
    if tokens.iter().any(|token| {
        matches!(&token.token, Token::Word(word)
            if word.quote_style.is_none()
                && matches!(word.keyword, Keyword::GENERATED | Keyword::PARTITION | Keyword::ALTER | Keyword::INCLUDE))
    }) {
        &PostgresGeneratedDialect
    } else {
        &PostgreSqlDialect {}
    }
}

impl Dialect for PostgresGeneratedDialect {
    postgres_common!();

    fn parse_statement(
        &self,
        parser: &mut Parser,
    ) -> Option<Result<sqlparser::ast::Statement, ParserError>> {
        crate::parse::ddl_compat::column_settings(parser)
    }

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        PostgreSqlDialect {}.get_next_precedence(parser)
    }

    fn parse_column_option(
        &self,
        parser: &mut Parser,
    ) -> Result<Option<Result<Option<ColumnOption>, ParserError>>, ParserError> {
        parse_column_option(parser)
    }

    fn ordered_bind_placeholder_style(&self) -> Option<BindPlaceholderStyle> {
        PostgreSqlDialect {}.ordered_bind_placeholder_style()
    }

    fn supports_string_literal_column_alias(&self, explicit: bool) -> bool {
        PostgreSqlDialect {}.supports_string_literal_column_alias(explicit)
    }

    fn supports_string_literal_table_alias(&self, explicit: bool) -> bool {
        PostgreSqlDialect {}.supports_string_literal_table_alias(explicit)
    }

    fn is_interval_qualifier(&self, keyword: Keyword) -> bool {
        PostgreSqlDialect {}.is_interval_qualifier(keyword)
    }

    pg_bool!(
        supports_add_column_if_not_exists,
        supports_attach_partition_of,
        supports_column_generic_options,
        supports_copy_from_stdin_data,
        supports_create_role_if_not_exists,
        supports_detach_partition_of,
        supports_table_inheritance_markers,
    );
}

pub(super) fn parse_column_option(
    parser: &mut Parser,
) -> Result<Option<Result<Option<ColumnOption>, ParserError>>, ParserError> {
    if let Some(option) = super::table_ddl::inline_index(parser)? {
        return Ok(Some(Ok(Some(option))));
    }
    // Backport the generated-expression branch of datafusion-sqlparser-rs#2820.
    if parser.peek_nth_token_ref(3).token != Token::LParen
        || !parser.parse_keywords(&[Keyword::GENERATED, Keyword::ALWAYS, Keyword::AS])
    {
        return Ok(None);
    }
    parser.expect_token(&Token::LParen)?;
    let expression = parser.parse_expr()?;
    parser.expect_token(&Token::RParen)?;
    let (generated_as, generation_expr_mode) = if parser.parse_keyword(Keyword::STORED) {
        (
            GeneratedAs::ExpStored,
            Some(GeneratedExpressionMode::Stored),
        )
    } else if parser.parse_keyword(Keyword::VIRTUAL) {
        (GeneratedAs::Always, Some(GeneratedExpressionMode::Virtual))
    } else {
        (GeneratedAs::Always, None)
    };
    Ok(Some(Ok(Some(ColumnOption::Generated {
        generated_as,
        sequence_options: None,
        generation_expr: Some(expression),
        generation_expr_mode,
        generated_keyword: true,
    }))))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0, nm_shard_postgres_source)))]
mod tests;
