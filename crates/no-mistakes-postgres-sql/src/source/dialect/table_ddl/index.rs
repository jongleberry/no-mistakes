//! Parameterized operator classes use a function-shaped name part so each
//! parameter belongs to its key, even in a multi-column index.
use super::{Parser, ParserError, Token, K};
use sqlparser::ast::{
    CreateIndex, FunctionArg, FunctionArgExpr, FunctionArgOperator, IndexColumn, ObjectNamePart,
    ObjectNamePartFunction, OrderBySort, Statement,
};

pub(super) fn parse(parser: &mut Parser<'_>) -> Result<Statement, ParserError> {
    let unique = parser.parse_keyword(K::UNIQUE);
    parser.expect_keyword(K::INDEX)?;
    let concurrently = parser.parse_keyword(K::CONCURRENTLY);
    let if_not_exists = parser.parse_keywords(&[K::IF, K::NOT, K::EXISTS]);
    let name = if !if_not_exists && parser.peek_keyword(K::ON) {
        None
    } else {
        Some(parser.parse_identifier()?.into())
    };
    parser.expect_keyword(K::ON)?;
    let table_name = parser.parse_object_name(false)?;
    let using = parser.parse_optional_using_then_index_type()?;
    let columns = parser.parse_parenthesized(|p| p.parse_comma_separated(key))?;
    let include = parser.parse_optional_include_columns()?;
    let nulls_distinct = if parser.parse_keyword(K::NULLS) {
        let distinct = !parser.parse_keyword(K::NOT);
        parser.expect_keyword(K::DISTINCT)?;
        Some(distinct)
    } else {
        None
    };
    let with = if parser.parse_keyword(K::WITH) {
        parser.parse_parenthesized(|p| p.parse_comma_separated(|p| p.parse_expr()))?
    } else {
        vec![]
    };
    if parser.parse_keyword(K::TABLESPACE) {
        parser.parse_identifier()?;
    }
    let predicate = if parser.parse_keyword(K::WHERE) {
        Some(parser.parse_expr()?)
    } else {
        None
    };
    Ok(Statement::CreateIndex(CreateIndex {
        unique,
        concurrently,
        if_not_exists,
        name,
        table_name,
        using,
        columns,
        include,
        nulls_distinct,
        with,
        predicate,
        r#async: false,
        index_options: vec![],
        alter_options: vec![],
    }))
}

fn key(parser: &mut Parser<'_>) -> Result<IndexColumn, ParserError> {
    let mut key = parser.parse_create_index_expr()?;
    let options = &mut key.column.options;
    if options.sort.is_some()
        || options.nulls_first.is_some()
        || !parser.consume_token(&Token::LParen)
    {
        return Ok(key);
    }
    let Some(class) = key.operator_class.as_mut() else {
        return parser.expected("operator class before parameters", parser.peek_token());
    };
    let Some(ObjectNamePart::Identifier(name)) = class.0.pop() else {
        return parser.expected("operator class name", parser.peek_token());
    };
    let args = parser.parse_comma_separated(|p| {
        let name = p.parse_identifier()?;
        p.expect_token(&Token::Eq)?;
        Ok(FunctionArg::Named {
            name,
            arg: FunctionArgExpr::Expr(p.parse_expr()?),
            operator: FunctionArgOperator::Equals,
        })
    })?;
    parser.expect_token(&Token::RParen)?;
    class
        .0
        .push(ObjectNamePart::Function(ObjectNamePartFunction {
            name,
            args,
        }));
    if parser.parse_keyword(K::ASC) {
        options.sort = Some(OrderBySort::Asc);
    } else if parser.parse_keyword(K::DESC) {
        options.sort = Some(OrderBySort::Desc);
    }
    if parser.parse_keyword(K::NULLS) {
        options.nulls_first =
            Some(parser.expect_one_of_keywords(&[K::FIRST, K::LAST])? == K::FIRST);
    }
    Ok(key)
}
