//! PostgreSQL temporal keys keep their ordinary AST column and reference facts.
//! The public source span includes the PERIOD and WITHOUT OVERLAPS modifiers.
use super::{Parser, ParserError, Token, K};
use sqlparser::ast::{
    AlterTableOperation, ForeignKeyConstraint, Ident, KeyOrIndexDisplay, NullsDistinctOption,
    PrimaryKeyConstraint, TableConstraint, UniqueConstraint,
};

// sqlparser treats a dangling WITHOUT as the last column's operator class.
// The clause belongs to the constraint grammar and must end in OVERLAPS.
pub(super) fn validate(value: &TableConstraint) -> Result<(), ParserError> {
    let columns = match value {
        TableConstraint::PrimaryKey(key) => &key.columns,
        TableConstraint::Unique(key) => &key.columns,
        _ => return Ok(()),
    };
    if columns.iter().any(|key| {
        key.operator_class.as_ref().is_some_and(|name| {
            matches!(&name.0[..], [sqlparser::ast::ObjectNamePart::Identifier(id)]
                if id.quote_style.is_none() && id.value.eq_ignore_ascii_case("WITHOUT"))
        })
    }) {
        return Err(ParserError::ParserError(
            "Expected OVERLAPS after WITHOUT".into(),
        ));
    }
    Ok(())
}

pub(super) fn add(parser: &mut Parser<'_>) -> Result<AlterTableOperation, ParserError> {
    parser.expect_keyword(K::ADD)?;
    let constraint = parse(parser)?;
    let not_valid = parser.parse_keywords(&[K::NOT, K::VALID]);
    Ok(AlterTableOperation::AddConstraint {
        constraint,
        not_valid,
    })
}

pub(super) fn not_null(parser: &mut Parser<'_>) -> Result<(Option<Ident>, Ident), ParserError> {
    let name = name(parser)?;
    parser.expect_keywords(&[K::NOT, K::NULL])?;
    let column = parser.parse_identifier()?;
    let _ = parser.parse_keywords(&[K::NO, K::INHERIT]);
    Ok((name, column))
}

fn name(parser: &mut Parser<'_>) -> Result<Option<Ident>, ParserError> {
    if parser.parse_keyword(K::CONSTRAINT) {
        Ok(Some(parser.parse_identifier()?))
    } else {
        Ok(None)
    }
}

pub(super) fn parse(parser: &mut Parser<'_>) -> Result<TableConstraint, ParserError> {
    let name = name(parser)?;
    if parser.parse_keywords(&[K::FOREIGN, K::KEY]) {
        return foreign_key(parser, name);
    }
    index_constraint(parser, name, false)
}

pub(super) fn index_constraint(
    parser: &mut Parser<'_>,
    name: Option<Ident>,
    inline: bool,
) -> Result<TableConstraint, ParserError> {
    let unique = parser.parse_keyword(K::UNIQUE);
    if !unique {
        parser.expect_keywords(&[K::PRIMARY, K::KEY])?;
    }
    let nulls_distinct = if unique && parser.parse_keyword(K::NULLS) {
        let not = parser.parse_keyword(K::NOT);
        parser.expect_keyword(K::DISTINCT)?;
        if not {
            NullsDistinctOption::NotDistinct
        } else {
            NullsDistinctOption::Distinct
        }
    } else {
        NullsDistinctOption::None
    };
    let columns = if inline {
        if !parser.peek_keyword(K::INCLUDE) {
            return parser.expected("INCLUDE", parser.peek_token());
        }
        Vec::new()
    } else {
        parser.expect_token(&Token::LParen)?;
        let mut columns = vec![parser.parse_identifier()?.into()];
        while parser.consume_token(&Token::Comma) {
            columns.push(parser.parse_identifier()?.into());
        }
        let _ = parser.parse_keywords(&[K::WITHOUT, K::OVERLAPS]);
        parser.expect_token(&Token::RParen)?;
        columns
    };
    let include = parser.parse_optional_include_columns()?;
    index_options(parser)?;
    let characteristics = parser.parse_constraint_characteristics()?;
    Ok(if unique {
        TableConstraint::Unique(UniqueConstraint {
            name,
            columns,
            include,
            characteristics,
            nulls_distinct,
            index_name: None,
            index_type_display: KeyOrIndexDisplay::None,
            index_type: None,
            index_options: vec![],
        })
    } else {
        TableConstraint::PrimaryKey(PrimaryKeyConstraint {
            name,
            columns,
            include,
            characteristics,
            index_name: None,
            index_type: None,
            index_options: vec![],
        })
    })
}

pub(super) fn index_options(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(K::WITH) {
        parser.parse_parenthesized(|p| p.parse_comma_separated(|p| p.parse_sql_option()))?;
    }
    if parser.parse_keywords(&[K::USING, K::INDEX, K::TABLESPACE]) {
        parser.parse_identifier()?;
    }
    Ok(())
}

fn foreign_columns(parser: &mut Parser<'_>) -> Result<Vec<Ident>, ParserError> {
    parser.expect_token(&Token::LParen)?;
    let mut columns = vec![parser.parse_identifier()?];
    while parser.consume_token(&Token::Comma) {
        let period = parser.parse_keyword(K::PERIOD);
        columns.push(parser.parse_identifier()?);
        if period {
            break;
        }
    }
    parser.expect_token(&Token::RParen)?;
    Ok(columns)
}

fn foreign_key(
    parser: &mut Parser<'_>,
    name: Option<Ident>,
) -> Result<TableConstraint, ParserError> {
    let columns = foreign_columns(parser)?;
    parser.expect_keyword(K::REFERENCES)?;
    let foreign_table = parser.parse_object_name(false)?;
    let referred_columns = if parser.peek_token_ref().token == Token::LParen {
        foreign_columns(parser)?
    } else {
        vec![]
    };
    let match_kind = if parser.parse_keyword(K::MATCH) {
        Some(parser.parse_match_kind()?)
    } else {
        None
    };
    let mut on_delete = None;
    let mut on_update = None;
    loop {
        if on_delete.is_none() && parser.parse_keywords(&[K::ON, K::DELETE]) {
            on_delete = Some(parser.parse_referential_action()?);
        } else if on_update.is_none() && parser.parse_keywords(&[K::ON, K::UPDATE]) {
            on_update = Some(parser.parse_referential_action()?);
        } else {
            break;
        }
    }
    Ok(TableConstraint::ForeignKey(ForeignKeyConstraint {
        name,
        columns,
        foreign_table,
        referred_columns,
        match_kind,
        on_delete,
        on_update,
        index_name: None,
        characteristics: parser.parse_constraint_characteristics()?,
    }))
}
