use super::{word, Parser, ParserError, Token, K};
use sqlparser::ast::{
    helpers::stmt_create_table::CreateTableBuilder, ColumnDef, ColumnOptionDef, CreateTable,
    DataType, Spanned, Statement,
};

pub(super) fn tail(parser: &mut Parser<'_>, table: &mut CreateTable) -> Result<(), ParserError> {
    if table.name.span().end == parser.get_current_token().span.end && parser.parse_keyword(K::OF) {
        parser.parse_object_name(false)?;
        if parser.consume_token(&Token::LParen) {
            loop {
                if let Some(constraint) = parser.parse_optional_table_constraint()? {
                    table.constraints.push(constraint);
                } else {
                    table.columns.push(typed_column(parser)?);
                }
                if !parser.consume_token(&Token::Comma) {
                    break;
                }
            }
            parser.expect_token(&Token::RParen)?;
        }
    }
    if parser.peek_keyword(K::USING) || parser.peek_keyword(K::WITHOUT) {
        storage(parser)?;
        if parser.parse_keyword(K::AS) {
            query(parser, table)?;
        }
    }
    Ok(())
}

fn typed_column(parser: &mut Parser<'_>) -> Result<ColumnDef, ParserError> {
    let name = parser.parse_identifier()?;
    let _ = parser.parse_keywords(&[K::WITH, K::OPTIONS]);
    let mut options = Vec::new();
    loop {
        let constraint = if parser.parse_keyword(K::CONSTRAINT) {
            Some(parser.parse_identifier()?)
        } else {
            None
        };
        let Some(option) = parser.parse_optional_column_option()? else {
            if constraint.is_some() {
                return parser.expected("column constraint", parser.peek_token());
            }
            break;
        };
        options.push(ColumnOptionDef {
            name: constraint,
            option,
        });
    }
    Ok(ColumnDef {
        name,
        data_type: DataType::Unspecified,
        options,
    })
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
    if parser.peek_token_ref().token == Token::LParen {
        let names = parser.maybe_parse(|p| {
            p.parse_parenthesized(|p| {
                p.parse_comma_separated(|p| {
                    Ok(ColumnDef {
                        name: p.parse_identifier()?,
                        data_type: DataType::Unspecified,
                        options: vec![],
                    })
                })
            })
        })?;
        if let Some(names) = names {
            table.columns = names;
        } else {
            super::definition::parse(parser, &mut table)?;
            storage(parser)?;
            return Ok(Statement::CreateTable(table));
        }
    }
    storage(parser)?;
    parser.expect_keyword(K::AS)?;
    query(parser, &mut table)?;
    Ok(Statement::CreateTable(table))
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
    if parser.parse_keywords(&[K::ON, K::COMMIT]) && !parser.parse_keyword(K::DROP) {
        parser.expect_one_of_keywords(&[K::PRESERVE, K::DELETE])?;
        parser.expect_keyword(K::ROWS)?;
    }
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
