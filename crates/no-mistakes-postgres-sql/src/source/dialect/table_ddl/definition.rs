use super::{constraint, Parser, ParserError, Token, K};
use sqlparser::ast::{ColumnOption, ColumnOptionDef, CreateTable, Ident};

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
    for (name, column) in required {
        let Some(definition) = table
            .columns
            .iter_mut()
            .find(|c| key(&c.name) == key(&column))
        else {
            return parser.expected("declared NOT NULL column", parser.peek_token());
        };
        definition.options.push(ColumnOptionDef {
            name,
            option: ColumnOption::NotNull,
        });
    }
    Ok(())
}

fn key(column: &Ident) -> String {
    if column.quote_style.is_some() {
        column.value.clone()
    } else {
        column.value.to_ascii_lowercase()
    }
}
