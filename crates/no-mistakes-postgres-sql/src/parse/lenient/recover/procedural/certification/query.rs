use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Word};

pub(super) fn parsed_perform(code: &[&TokenWithSpan]) -> Option<Statement> {
    let first = code.first()?;
    let select = TokenWithSpan::new(
        Token::Word(Word {
            value: "SELECT".into(),
            quote_style: None,
            keyword: Keyword::SELECT,
        }),
        first.span,
    );
    let mut with_select = Vec::with_capacity(code.len() + 1);
    with_select.push(&select);
    with_select.extend_from_slice(code);
    let statement = parsed_located_statement(&with_select)?;
    // PERFORM requires a target list and discards its result.
    matches!(
        &statement,
        Statement::Query(query)
            if !matches!(
                query.body.as_ref(),
                sqlparser::ast::SetExpr::Select(s) if s.projection.is_empty() || s.into.is_some()
            )
    )
    .then_some(statement)
}

pub(super) fn parsed_located_statement(code: &[&TokenWithSpan]) -> Option<Statement> {
    if code
        .iter()
        .any(|item| super::super::ranges::marker(&item.token))
    {
        return None;
    }
    let mut tokens: Vec<_> = code.iter().map(|item| (*item).clone()).collect();
    super::super::super::query_locks::rewrite_located(&mut tokens);
    super::super::super::between::normalize_symmetric(&mut tokens).then_some(())?;
    super::super::super::select_into::normalize(&mut tokens).then_some(())?;
    crate::parse::named_arguments::accept_infix(&mut tokens);
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let statement = parser.parse_statement().ok()?;
    (parser.peek_token().token == Token::EOF).then_some(statement)
}
