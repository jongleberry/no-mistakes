use super::{Dialect, Keyword, Parser, ParserError, PostgreSqlDialect, Precedence, Token, TypeId};
use sqlparser::ast::{ColumnOption, GeneratedAs, GeneratedExpressionMode};
use sqlparser::dialect::BindPlaceholderStyle;
use sqlparser::tokenizer::TokenWithSpan;

#[derive(Debug)]
struct PostgresGeneratedDialect;

pub(crate) fn dialect_for(tokens: &[TokenWithSpan]) -> &'static dyn Dialect {
    if tokens.iter().any(|token| {
        matches!(&token.token, Token::Word(word)
            if word.quote_style.is_none() && word.keyword == Keyword::GENERATED)
    }) {
        &PostgresGeneratedDialect
    } else {
        &PostgreSqlDialect {}
    }
}

impl Dialect for PostgresGeneratedDialect {
    postgres_common!();

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        PostgreSqlDialect {}.get_next_precedence(parser)
    }

    fn parse_column_option(
        &self,
        parser: &mut Parser,
    ) -> Result<Option<Result<Option<ColumnOption>, ParserError>>, ParserError> {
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

    fn is_custom_type_typed_string(&self, keyword: Keyword, qualified: bool) -> bool {
        PostgreSqlDialect {}.is_custom_type_typed_string(keyword, qualified)
    }

    pg_bool!(
        supports_add_column_if_not_exists,
        supports_attach_partition_of,
        supports_column_generic_options,
        supports_copy_from_stdin_data,
        supports_create_role_if_not_exists,
        supports_detach_partition_of,
        supports_empty_projections,
        supports_table_inheritance_markers,
    );
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0, nm_shard_postgres_source)))]
mod tests {
    use super::*;

    #[test]
    fn generated_dialect_forwards_postgres_hooks() {
        let generated = PostgresGeneratedDialect;
        let postgres = PostgreSqlDialect {};
        assert_eq!(
            generated.ordered_bind_placeholder_style(),
            postgres.ordered_bind_placeholder_style()
        );
        for explicit in [false, true] {
            assert_eq!(
                generated.supports_string_literal_column_alias(explicit),
                postgres.supports_string_literal_column_alias(explicit)
            );
            assert_eq!(
                generated.supports_string_literal_table_alias(explicit),
                postgres.supports_string_literal_table_alias(explicit)
            );
            assert_eq!(
                generated.is_custom_type_typed_string(Keyword::DATE, explicit),
                postgres.is_custom_type_typed_string(Keyword::DATE, explicit)
            );
        }
        assert_eq!(
            generated.is_interval_qualifier(Keyword::DAY),
            postgres.is_interval_qualifier(Keyword::DAY)
        );
    }
}
