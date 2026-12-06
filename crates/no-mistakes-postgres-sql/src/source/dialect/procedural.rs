use super::{Dialect, Keyword, Parser, ParserError, PostgreSqlDialect, Precedence, Token, TypeId};
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgumentList, FunctionArguments, Ident,
    ObjectName,
};

#[derive(Debug)]
pub(crate) struct ProceduralDialect;

impl Dialect for ProceduralDialect {
    postgres_common!();

    fn is_interval_qualifier(&self, kw: Keyword) -> bool {
        PostgreSqlDialect {}.is_interval_qualifier(kw)
    }

    pg_bool!(
        supports_empty_projections,
        supports_table_inheritance_markers,
    );

    fn parse_prefix(&self, parser: &mut Parser) -> Option<Result<Expr, ParserError>> {
        parser
            .parse_keywords(&[Keyword::COLLATION, Keyword::FOR])
            .then(|| collation_for(parser))
    }

    fn get_next_precedence(&self, parser: &Parser) -> Option<Result<u8, ParserError>> {
        if is_null_operator(parser) {
            return Some(Ok(self.prec_value(Precedence::Is)));
        }
        PostgreSqlDialect {}.get_next_precedence(parser)
    }

    fn parse_infix(
        &self,
        parser: &mut Parser,
        expression: &Expr,
        _precedence: u8,
    ) -> Option<Result<Expr, ParserError>> {
        is_null_operator(parser).then(|| {
            parser.next_token();
            Ok(Expr::IsNull(Box::new(expression.clone())))
        })
    }
}

fn is_null_operator(parser: &Parser) -> bool {
    matches!(&parser.peek_token_ref().token, Token::Word(word)
        if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("isnull"))
}

fn collation_for(parser: &mut Parser) -> Result<Expr, ParserError> {
    parser.expect_token(&Token::LParen)?;
    let value = parser.parse_expr()?;
    parser.expect_token(&Token::RParen)?;
    // PostgreSQL lowers COLLATION FOR to this built-in call.
    Ok(Expr::Function(Function {
        name: ObjectName::from(vec![
            Ident::new("pg_catalog"),
            Ident::new("pg_collation_for"),
        ]),
        uses_odbc_syntax: false,
        parameters: FunctionArguments::None,
        args: FunctionArguments::List(FunctionArgumentList {
            duplicate_treatment: None,
            args: vec![FunctionArg::Unnamed(FunctionArgExpr::Expr(value))],
            clauses: Vec::new(),
        }),
        filter: None,
        null_treatment: None,
        over: None,
        within_group: Vec::new(),
    }))
}
