use super::{definition, word, Parser, ParserError, Token, K};
use sqlparser::ast::{
    helpers::stmt_create_table::CreateTableBuilder, ColumnDef, CreateTable, CreateTableLike,
    CreateTableLikeKind, CreateTableOptions, DataType, Spanned, Statement,
};

pub(super) fn tail(parser: &mut Parser<'_>, table: &mut CreateTable) -> Result<(), ParserError> {
    let typed =
        table.name.span().end == parser.get_current_token().span.end && parser.parse_keyword(K::OF);
    if typed {
        parser.parse_object_name(false)?;
        if parser.consume_token(&Token::LParen) {
            definition::typed_elements(parser, table)?;
        }
        definition::partition_by(parser)?;
        storage(parser)?;
        return Ok(());
    }
    let has_options = !matches!(table.table_options, CreateTableOptions::None);
    let has_tablespace = matches!(table.table_options, CreateTableOptions::Plain(_));
    let before = parser.index();
    if !has_options && table.on_commit.is_none() {
        storage(parser)?;
    } else if !has_tablespace {
        if table.on_commit.is_none() {
            on_commit(parser)?;
        }
        tablespace(parser)?;
    }
    if parser.index() > before
        && table.like.is_none()
        && table.partition_of.is_none()
        && table.partition_by.is_none()
        && table.inherits.is_none()
        && parser.parse_keyword(K::AS)
    {
        query(parser, table)?;
    }
    Ok(())
}

// sqlparser requires a data type after each name in a CTAS column list.
// PostgreSQL derives those types from the query.
pub(super) fn table(parser: &mut Parser<'_>) -> Result<Statement, ParserError> {
    let scope = parser.parse_one_of_keywords(&[K::LOCAL, K::GLOBAL]);
    let temporary = parser
        .parse_one_of_keywords(&[K::TEMP, K::TEMPORARY])
        .is_some();
    if scope.is_some() && !temporary {
        return parser.expected("TEMPORARY", parser.peek_token());
    }
    let unlogged = !temporary && parser.parse_keyword(K::UNLOGGED);
    parser.expect_keyword(K::TABLE)?;
    let if_not_exists = parser.parse_keywords(&[K::IF, K::NOT, K::EXISTS]);
    let mut table = CreateTableBuilder::new(parser.parse_object_name(false)?)
        .temporary(temporary)
        .unlogged(unlogged)
        .global(scope.map(|k| k == K::GLOBAL))
        .if_not_exists(if_not_exists)
        .build();
    table.like = parse_like(parser)?;
    if parser.peek_token_ref().token == Token::LParen {
        let names = if table.like.is_none() {
            parser.maybe_parse(|p| {
                p.parse_parenthesized(|p| {
                    p.parse_comma_separated(|p| {
                        Ok(ColumnDef {
                            name: p.parse_identifier()?,
                            data_type: DataType::Unspecified,
                            options: vec![],
                        })
                    })
                })
            })?
        } else {
            None
        };
        if let Some(names) = names {
            table.columns = names;
        } else {
            definition::parse(parser, &mut table)?;
            inherits(parser, &mut table)?;
            definition::partition_by(parser)?;
            storage(parser)?;
            return Ok(Statement::CreateTable(table));
        }
    } else if table.like.is_some() {
        inherits(parser, &mut table)?;
        definition::partition_by(parser)?;
        storage(parser)?;
        return Ok(Statement::CreateTable(table));
    }
    storage(parser)?;
    parser.expect_keyword(K::AS)?;
    query(parser, &mut table)?;
    Ok(Statement::CreateTable(table))
}

fn parse_like(parser: &mut Parser<'_>) -> Result<Option<CreateTableLikeKind>, ParserError> {
    parser.maybe_parse(|p| {
        p.expect_token(&Token::LParen)?;
        p.expect_keyword(K::LIKE)?;
        let name = p.parse_object_name(false)?;
        p.expect_token(&Token::RParen)?;
        Ok(CreateTableLikeKind::Parenthesized(CreateTableLike {
            name,
            defaults: None,
        }))
    })
}

fn inherits(parser: &mut Parser<'_>, table: &mut CreateTable) -> Result<(), ParserError> {
    if parser.parse_keyword(K::INHERITS) {
        table.inherits =
            Some(parser.parse_parenthesized(|p| {
                p.parse_comma_separated(|p| p.parse_object_name(false))
            })?);
    }
    Ok(())
}

fn storage(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(K::USING) {
        parser.parse_identifier()?;
    }
    if parser.parse_keyword(K::WITHOUT) {
        if !word(parser, "OIDS") {
            return parser.expected("OIDS", parser.peek_token());
        }
    } else if parser.parse_keyword(K::WITH) {
        parser.parse_parenthesized(|p| p.parse_comma_separated(|p| p.parse_sql_option()))?;
    }
    on_commit(parser)?;
    tablespace(parser)
}

fn on_commit(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keywords(&[K::ON, K::COMMIT]) && !parser.parse_keyword(K::DROP) {
        parser.expect_one_of_keywords(&[K::PRESERVE, K::DELETE])?;
        parser.expect_keyword(K::ROWS)?;
    }
    Ok(())
}

fn tablespace(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(K::TABLESPACE) {
        parser.parse_identifier()?;
    }
    Ok(())
}

fn query(parser: &mut Parser<'_>, table: &mut CreateTable) -> Result<(), ParserError> {
    if parser.parse_keyword(K::EXECUTE) {
        parser.parse_identifier()?;
        if parser.peek_token_ref().token == Token::LParen {
            parser.parse_parenthesized(|p| p.parse_comma_separated(|p| p.parse_expr()))?;
        }
    } else {
        table.query = Some(parser.parse_query()?);
    }
    if parser.parse_keyword(K::WITH) {
        let _ = parser.parse_keyword(K::NO);
        parser.expect_keyword(K::DATA)?;
    }
    Ok(())
}
