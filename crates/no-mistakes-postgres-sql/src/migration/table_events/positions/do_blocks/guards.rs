use super::word;
mod apply;
mod query;
use crate::schema_state::{
    regclass::{self, Reference},
    SqlQualifiedName,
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
    },
    Table {
        schema: String,
        name: String,
    },
    Index {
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
    pub(super) fn parse(code: &[&TokenWithSpan]) -> Option<Self> {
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
        let value = |column| string(pairs.iter().find(|(key, _)| key == column)?.1);
        match parts.as_slice() {
            [catalog] | [_, catalog]
                if catalog == "pg_constraint" && (parts.len() == 1 || parts[0] == "pg_catalog") =>
            {
                let name = value("conname")?;
                let relation = match pairs.len() {
                    1 => None,
                    2 => {
                        let (_, expr) = pairs.iter().find(|(key, _)| key == "conrelid")?;
                        let Reference::Name(relation) = regclass::reference(expr)? else {
                            return None;
                        };
                        Some(relation)
                    }
                    _ => return None,
                };
                Some(Self::Constraint { name, relation })
            }
            [catalog] | [_, catalog]
                if catalog == "pg_indexes"
                    && (parts.len() == 1 || parts[0] == "pg_catalog")
                    && pairs.len() == 3 =>
            {
                Some(Self::Index {
                    schema: value("schemaname")?,
                    table: value("tablename")?,
                    name: value("indexname")?,
                })
            }
            [catalog] | [_, catalog]
                if catalog == "pg_class"
                    && (parts.len() == 1 || parts[0] == "pg_catalog")
                    && pairs.len() == 2 =>
            {
                let (_, namespace) = pairs.iter().find(|(key, _)| key == "relnamespace")?;
                let schema = crate::schema_state::oid_literals::literal(namespace, "regnamespace")?
                    .clone()
                    .into_string()?;
                let [schema] = crate::decoded_parts(&schema).try_into().ok()?;
                Some(Self::Table {
                    schema,
                    name: value("relname")?,
                })
            }
            [schema, view]
                if schema == "information_schema" && view == "tables" && pairs.len() == 2 =>
            {
                Some(Self::Table {
                    schema: value("table_schema")?,
                    name: value("table_name")?,
                })
            }
            [schema, view]
                if schema == "information_schema" && view == "columns" && pairs.len() == 3 =>
            {
                Some(Self::Column {
                    schema: value("table_schema")?,
                    table: value("table_name")?,
                    name: value("column_name")?,
                })
            }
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
