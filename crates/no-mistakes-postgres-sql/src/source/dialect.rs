//! PostgreSQL dialect that refuses `ON` as a select-item alias before `CONFLICT`.
use sqlparser::dialect::{Dialect, PostgreSqlDialect, Precedence};
use sqlparser::keywords::Keyword;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;
use std::any::TypeId;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct PostgresSourceDialect;

macro_rules! pg_bool {
    ($($name:ident),* $(,)?) => {
        $(
            fn $name(&self) -> bool {
                PostgreSqlDialect {}.$name()
            }
        )*
    };
}

macro_rules! postgres_common {
    () => {
        fn dialect(&self) -> TypeId {
            // Preserve PostgreSQL parser branches that match on dialect TypeId.
            TypeId::of::<PostgreSqlDialect>()
        }

        fn identifier_quote_style(&self, identifier: &str) -> Option<char> {
            PostgreSqlDialect {}.identifier_quote_style(identifier)
        }

        fn is_delimited_identifier_start(&self, ch: char) -> bool {
            PostgreSqlDialect {}.is_delimited_identifier_start(ch)
        }

        fn is_identifier_start(&self, ch: char) -> bool {
            PostgreSqlDialect {}.is_identifier_start(ch)
        }

        fn is_identifier_part(&self, ch: char) -> bool {
            PostgreSqlDialect {}.is_identifier_part(ch)
        }

        fn is_reserved_for_identifier(&self, kw: Keyword) -> bool {
            PostgreSqlDialect {}.is_reserved_for_identifier(kw)
        }

        fn is_table_alias(&self, kw: &Keyword, parser: &mut Parser) -> bool {
            PostgreSqlDialect {}.is_table_alias(kw, parser)
        }

        // PostgreSQL does not reserve `partition`, so it can alias a table.
        // Before `(`, `BY` or `OF` it stays the start of a clause.
        fn is_table_factor_alias(&self, explicit: bool, kw: &Keyword, parser: &mut Parser) -> bool {
            if *kw == Keyword::PARTITION
                && parser.peek_token_ref().token != Token::LParen
                && !parser.peek_keyword(Keyword::BY)
                && !parser.peek_keyword(Keyword::OF)
            {
                return true;
            }
            explicit || self.is_table_alias(kw, parser)
        }

        fn is_custom_operator_part(&self, ch: char) -> bool {
            PostgreSqlDialect {}.is_custom_operator_part(ch)
        }

        fn is_custom_type_typed_string(&self, first_keyword: Keyword, qualified: bool) -> bool {
            PostgreSqlDialect {}.is_custom_type_typed_string(first_keyword, qualified)
        }

        fn prec_value(&self, prec: Precedence) -> u8 {
            PostgreSqlDialect {}.prec_value(prec)
        }

        fn allow_extract_custom(&self) -> bool {
            PostgreSqlDialect {}.allow_extract_custom()
        }

        fn allow_extract_single_quotes(&self) -> bool {
            PostgreSqlDialect {}.allow_extract_single_quotes()
        }

        pg_bool!(
            supports_array_typedef_with_brackets,
            supports_aliased_function_args,
            supports_alter_column_type_using,
            supports_alter_user_as_alter_role,
            supports_bitwise_shift_operators,
            supports_comma_separated_trim,
            supports_comment_on,
            supports_comment_optimizer_hint,
            supports_comparison_in_between_low_bound,
            supports_create_group,
            supports_create_index_with_clause,
            supports_create_table_like_parenthesized,
            supports_cte_materialization,
            supports_drop_group,
            supports_empty_projections,
            supports_exclude_constraint,
            supports_explain_with_utility_options,
            supports_factorial_operator,
            supports_filter_during_aggregation,
            supports_geometric_types,
            supports_group_by_expr,
            supports_insert_table_alias,
            supports_interval_options,
            supports_left_associative_joins_without_parens,
            supports_listen_notify,
            supports_load_extension,
            supports_named_fn_args_with_assignment_operator,
            supports_named_fn_args_with_colon_operator,
            supports_named_fn_args_with_expr_name,
            supports_nested_comments,
            supports_non_decimal_integer_literals,
            supports_notnull_operator,
            supports_numeric_literal_underscores,
            supports_order_by_using_operator,
            supports_select_wildcard_with_alias,
            supports_set_names,
            supports_sql_option_without_value,
            supports_string_escape_constant,
            supports_tilde_like_match_operator,
            supports_unicode_string_literal,
            supports_xml_expressions,
        );
    };
}

impl Dialect for PostgresSourceDialect {
    postgres_common!();
    pg_bool!(
        supports_add_column_if_not_exists,
        supports_attach_partition_of,
        supports_detach_partition_of,
        supports_table_inheritance_markers,
    );

    fn parse_statement(
        &self,
        parser: &mut Parser,
    ) -> Option<Result<sqlparser::ast::Statement, ParserError>> {
        crate::parse::ddl_compat::column_settings(parser)
            .or_else(|| ddl::parse(parser))
            .or_else(|| table_ddl::parse(parser))
            .or_else(|| create::parse(parser))
            .or_else(|| utility::parse(parser))
            .or_else(|| grant::parse(parser))
    }

    fn parse_column_option(
        &self,
        parser: &mut Parser,
    ) -> Result<Option<Result<Option<sqlparser::ast::ColumnOption>, ParserError>>, ParserError>
    {
        if let Some(option) = table_ddl::column_option(parser)? {
            return Ok(Some(Ok(Some(option))));
        }
        generated::parse_column_option(parser)
    }

    fn is_select_item_alias(&self, explicit: bool, kw: &Keyword, parser: &mut Parser) -> bool {
        if !explicit && *kw == Keyword::ON && parser.peek_keyword(Keyword::CONFLICT) {
            return false;
        }
        PostgreSqlDialect {}.is_select_item_alias(explicit, kw, parser)
    }

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        // sqlparser 0.64 assigns `:=` unknown precedence so it is not an infix
        // operator. Parenthesized assignments still need that infix form.
        if parser.peek_token_ref().token == Token::Assignment {
            return Some(Ok(self.prec_value(Precedence::PgOther)));
        }
        PostgreSqlDialect {}.get_next_precedence(parser)
    }
}

mod create;
mod ddl;
mod generated;
mod grant;
mod routine;
mod table_ddl;
mod utility;
pub(crate) use generated::dialect_for;
pub(super) use table_ddl::alter_ddl;

mod procedural;
pub(crate) use procedural::ProceduralDialect;

#[cfg(all(test, any(nm_shard_all, nm_shard_2, nm_shard_postgres_source)))]
mod tests;
