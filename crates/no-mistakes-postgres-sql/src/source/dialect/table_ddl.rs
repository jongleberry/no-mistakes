//! PostgreSQL table and index clauses absent from sqlparser's generic DDL.
mod alter;
mod column;
mod constraint;
mod create;
mod definition;
mod index;

use sqlparser::{
    ast::{ColumnOption, ObjectType, Statement},
    keywords::Keyword as K,
    parser::{Parser, ParserError},
    tokenizer::Token,
};

pub(in crate::source) use alter::alter_ddl;

pub(super) fn parse(parser: &mut Parser<'_>) -> Option<Result<Statement, ParserError>> {
    if parser.parse_keywords(&[K::DROP, K::INDEX, K::CONCURRENTLY]) {
        return Some(drop_index(parser));
    }
    if !parser.peek_keyword(K::CREATE) {
        return None;
    }
    let mut offset = 1;
    while offset < 3
        && matches!(&parser.peek_nth_token_ref(offset).token, Token::Word(w)
        if matches!(w.keyword, K::TEMPORARY | K::TEMP | K::LOCAL | K::GLOBAL | K::UNLOGGED | K::UNIQUE))
    {
        offset += 1;
    }
    if !matches!(&parser.peek_nth_token_ref(offset).token, Token::Word(w)
        if matches!(w.keyword, K::TABLE | K::INDEX))
    {
        return None;
    }
    parser.next_token();
    Some(create(parser))
}

fn drop_index(parser: &mut Parser<'_>) -> Result<Statement, ParserError> {
    let if_exists = parser.parse_keywords(&[K::IF, K::EXISTS]);
    let name = parser.parse_object_name(false)?;
    Ok(Statement::Drop {
        object_type: ObjectType::Index,
        if_exists,
        names: vec![name],
        cascade: false,
        restrict: parser.parse_keyword(K::RESTRICT),
        temporary: false,
        purge: false,
        table: None,
    })
}

pub(super) fn create(parser: &mut Parser<'_>) -> Result<Statement, ParserError> {
    let mut statement = match parser.try_parse(|p| p.parse_create()) {
        Ok(statement) => statement,
        Err(ParserError::RecursionLimitExceeded) => {
            return Err(ParserError::RecursionLimitExceeded)
        }
        Err(error) if parser.peek_keyword(K::INDEX) || parser.peek_keyword(K::UNIQUE) => {
            return parser.maybe_parse(index::parse)?.ok_or(error);
        }
        Err(error) => {
            let mut statement = parser.maybe_parse(create::table)?.ok_or(error)?;
            if let Statement::CreateTable(table) = &mut statement {
                table
                    .constraints
                    .iter()
                    .try_for_each(constraint::validate)?;
            }
            return Ok(statement);
        }
    };
    match &mut statement {
        Statement::CreateIndex(index)
            if index.predicate.is_none() && parser.parse_keyword(K::TABLESPACE) =>
        {
            parser.parse_identifier()?;
            if parser.parse_keyword(K::WHERE) {
                index.predicate = Some(parser.parse_expr()?);
            }
        }
        Statement::CreateTable(table) => {
            if table.global.is_some() && !table.temporary {
                return Err(ParserError::ParserError(
                    "LOCAL or GLOBAL requires TEMPORARY".into(),
                ));
            }
            if table.query.is_none() {
                create::tail(parser, table)?;
                table
                    .constraints
                    .iter()
                    .try_for_each(constraint::validate)?;
            }
        }
        _ => {}
    }
    Ok(statement)
}

// These PostgreSQL words have no sqlparser Keyword variant.
fn word(parser: &mut Parser<'_>, expected: &str) -> bool {
    if matches!(&parser.peek_token_ref().token, Token::Word(w)
        if w.quote_style.is_none() && w.value.eq_ignore_ascii_case(expected))
    {
        parser.next_token();
        return true;
    }
    false
}

fn storage(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.expect_one_of_keywords(&[K::PLAIN, K::EXTERNAL, K::EXTENDED, K::MAIN, K::DEFAULT])?;
    Ok(())
}

pub(super) fn column_option(parser: &mut Parser<'_>) -> Result<Option<ColumnOption>, ParserError> {
    if parser.parse_keywords(&[K::NOT, K::NULL, K::NO, K::INHERIT]) {
        return Ok(Some(ColumnOption::NotNull));
    }
    let start = parser.index();
    if parser.parse_keyword(K::STORAGE) {
        storage(parser)?;
    } else if parser.parse_keyword(K::COMPRESSION) {
        parser.parse_identifier()?;
    } else {
        return Ok(None);
    }
    let tokens = (start..parser.index())
        .map(|index| &parser.token_at(index).token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .cloned()
        .collect();
    Ok(Some(ColumnOption::DialectSpecific(tokens)))
}

pub(super) fn inline_index(parser: &mut Parser<'_>) -> Result<Option<ColumnOption>, ParserError> {
    // sqlparser leaves INCLUDE unconsumed on inline index constraints.
    if parser.peek_keyword(K::UNIQUE) || parser.peek_keyword(K::PRIMARY) {
        if let Some(key) = parser.maybe_parse(|p| constraint::index_constraint(p, None, true))? {
            return Ok(match key {
                sqlparser::ast::TableConstraint::Unique(key) => Some(ColumnOption::Unique(key)),
                sqlparser::ast::TableConstraint::PrimaryKey(key) => {
                    Some(ColumnOption::PrimaryKey(key))
                }
                _ => None,
            });
        }
    }
    Ok(None)
}
