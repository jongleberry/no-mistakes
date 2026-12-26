use super::{constraint, Parser, ParserError, Token, K};
use sqlparser::ast::{ColumnDef, ColumnOption, ColumnOptionDef, CreateTable, DataType, Ident};

// The fallback owns only extensions that the native CREATE TABLE rejected.
pub(super) fn parse(parser: &mut Parser<'_>, table: &mut CreateTable) -> Result<(), ParserError> {
    let mut required = Vec::new();
    parser.expect_token(&Token::LParen)?;
    loop {
        if let Some((name, column)) = parser.maybe_parse(constraint::not_null)? {
            required.push((name, column));
        } else if let Some(constraint) = parser.maybe_parse(constraint::parse)? {
            table.constraints.push(constraint);
        } else if let Some(constraint) = parser.parse_optional_table_constraint()? {
            table.constraints.push(constraint);
        } else {
            let column = parser.parse_column_def()?;
            if matches!(
                column.options.last().map(|o| &o.option),
                Some(ColumnOption::Unique(_) | ColumnOption::PrimaryKey(_))
            ) {
                constraint::index_options(parser)?;
            }
            table.columns.push(column);
        }
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    parser.expect_token(&Token::RParen)?;
    partition_by(parser)?;
    attach_not_null(parser, table, required)
}

pub(super) fn typed_elements(
    parser: &mut Parser<'_>,
    table: &mut CreateTable,
) -> Result<(), ParserError> {
    if parser.consume_token(&Token::RParen) {
        return Ok(());
    }
    let mut required = Vec::new();
    loop {
        if let Some((name, column)) = parser.maybe_parse(constraint::not_null)? {
            required.push((name, column));
        } else if let Some(constraint) = parser.maybe_parse(constraint::parse)? {
            table.constraints.push(constraint);
        } else if let Some(constraint) = parser.parse_optional_table_constraint()? {
            table.constraints.push(constraint);
        } else {
            table.columns.push(typed_column(parser)?);
        }
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    parser.expect_token(&Token::RParen)?;
    for (name, column) in required {
        if let Some(definition) = table
            .columns
            .iter_mut()
            .find(|c| key(&c.name) == key(&column))
        {
            definition.options.push(ColumnOptionDef {
                name,
                option: ColumnOption::NotNull,
            });
        }
    }
    Ok(())
}

pub(super) fn partition_by(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keywords(&[K::PARTITION, K::BY]) {
        parser.expect_one_of_keywords(&[K::HASH, K::LIST, K::RANGE])?;
        parser.parse_parenthesized(|p| {
            p.parse_comma_separated(|p| {
                p.parse_expr()?;
                if matches!(p.peek_token_ref().token, Token::Word(_)) {
                    p.parse_object_name(false)?;
                }
                Ok(())
            })
        })?;
    }
    Ok(())
}

fn attach_not_null(
    parser: &Parser<'_>,
    table: &mut CreateTable,
    required: Vec<(Option<Ident>, Ident)>,
) -> Result<(), ParserError> {
    for (name, column) in required {
        let Some(definition) = table
            .columns
            .iter_mut()
            .find(|c| key(&c.name) == key(&column))
        else {
            if table.like.is_some() {
                continue;
            }
            return parser.expected("declared NOT NULL column", parser.peek_token());
        };
        definition.options.push(ColumnOptionDef {
            name,
            option: ColumnOption::NotNull,
        });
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

fn key(column: &Ident) -> String {
    if column.quote_style.is_some() {
        column.value.clone()
    } else {
        column.value.to_ascii_lowercase()
    }
}
