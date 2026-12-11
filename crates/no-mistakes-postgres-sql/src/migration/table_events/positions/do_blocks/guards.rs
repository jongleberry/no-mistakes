use super::super::word;
mod apply;
mod query;
use crate::schema_state::{
    regclass::{self, Reference},
    CatalogGuardBinding, SqlQualifiedName,
};
use sqlparser::ast::Expr;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::TokenWithSpan;

pub(in crate::migration) enum CatalogGuard {
    Constraint {
        name: String,
        relation: Option<SqlQualifiedName>,
        catalog_qualified: bool,
    },
    Table {
        binding: CatalogGuardBinding,
        schema: String,
        name: String,
    },
    Index {
        binding: CatalogGuardBinding,
        schema: String,
        table: String,
        name: String,
    },
    Column {
        schema: String,
        table: String,
        name: String,
    },
}

impl CatalogGuard {
    pub(in crate::migration::table_events::positions) fn parse(
        code: &[&TokenWithSpan],
    ) -> Option<Self> {
        let [first, ..] = code else { return None };
        let start = usize::from(word(first, "BEGIN"));
        let [if_keyword, not_keyword, exists, ..] = &code[start..] else {
            return None;
        };
        if !word(if_keyword, "IF") || !word(not_keyword, "NOT") || !word(exists, "EXISTS") {
            return None;
        }
        let tokens = code[start + 1..]
            .iter()
            .map(|token| (*token).clone())
            .collect();
        let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
        let Expr::Exists {
            subquery,
            negated: true,
        } = parser.parse_expr().ok()?
        else {
            return None;
        };
        if !parser.parse_keyword(Keyword::THEN)
            || ![Keyword::ALTER, Keyword::CREATE]
                .into_iter()
                .any(|keyword| {
                    matches!(&parser.peek_token().token, sqlparser::tokenizer::Token::Word(word)
                    if word.quote_style.is_none() && word.keyword == keyword)
                })
        {
            return None;
        }
        let (parts, pairs) = query::lookup(&subquery)?;
        Self::from_lookup(&parts, &pairs)
    }

    fn from_lookup(parts: &[String], pairs: &[query::Comparison<'_>]) -> Option<Self> {
        let (schema, catalog) = match parts {
            [catalog] => ("pg_catalog", catalog.as_str()),
            [schema, catalog] => (schema.as_str(), catalog.as_str()),
            _ => return None,
        };
        let binding = if parts.len() == 1 {
            CatalogGuardBinding::SearchPath
        } else {
            CatalogGuardBinding::Qualified
        };
        let field = |column| {
            pairs
                .iter()
                .find(|(key, _)| key == column)
                .map(|(_, expr)| *expr)
        };
        let value = |column| string(field(column)?);
        match (schema, catalog, pairs.len()) {
            ("pg_catalog", "pg_constraint", 1) => Some(Self::Constraint {
                name: value("conname")?,
                relation: None,
                catalog_qualified: parts.len() == 2,
            }),
            ("pg_catalog", "pg_constraint", 2) => {
                let Reference::Name(relation) = regclass::reference(field("conrelid")?)? else {
                    return None;
                };
                Some(Self::Constraint {
                    name: value("conname")?,
                    relation: Some(relation),
                    catalog_qualified: parts.len() == 2,
                })
            }
            ("pg_catalog", "pg_indexes", 3) => Some(Self::Index {
                binding,
                schema: value("schemaname")?,
                table: value("tablename")?,
                name: value("indexname")?,
            }),
            ("pg_catalog", "pg_class", 2) => {
                let schema = crate::schema_state::oid_literals::literal(
                    field("relnamespace")?,
                    "regnamespace",
                )?
                .clone()
                .into_string()?;
                let schema = namespace_name(&schema)?;
                Some(Self::Table {
                    binding,
                    schema,
                    name: value("relname")?,
                })
            }
            ("information_schema", "tables", 2) => Some(Self::Table {
                binding,
                schema: value("table_schema")?,
                name: value("table_name")?,
            }),
            ("information_schema", "columns", 3) => Some(Self::Column {
                schema: value("table_schema")?,
                table: value("table_name")?,
                name: value("column_name")?,
            }),
            _ => None,
        }
    }
}

fn string(expr: &Expr) -> Option<String> {
    let Expr::Value(value) = expr else {
        return None;
    };
    value.clone().into_string()
}

fn namespace_name(literal: &str) -> Option<String> {
    if literal.trim().parse::<u32>().is_ok() {
        return None;
    }
    let [schema] = crate::decoded_parts(literal).try_into().ok()?;
    Some(schema)
}
