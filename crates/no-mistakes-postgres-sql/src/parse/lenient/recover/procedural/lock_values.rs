use super::{assignment, boundary, declaration, labels::unlabeled, word, BodyState};
use sqlparser::ast::Expr;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

impl BodyState {
    pub(in super::super) fn lock_value(&mut self, tokens: &[TokenWithSpan]) -> Option<Expr> {
        let located: Vec<_> = tokens
            .iter()
            .filter(|token| !matches!(token.token, Token::Whitespace(_)))
            .collect();
        let bare: Vec<_> = located.iter().map(|token| &token.token).collect();
        let value = value_offset(self, &bare)?;
        let mut tokens = located[value..]
            .iter()
            .map(|token| (*token).clone())
            .collect();
        super::super::query_locks::rewrite_located(&mut tokens);
        let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
        let value = parser.parse_expr().ok()?;
        (parser.peek_token().token == Token::EOF).then_some(value)
    }
}

fn value_offset(state: &mut BodyState, code: &[&Token]) -> Option<usize> {
    let body = unlabeled(code);
    let offset = code.len() - body.len();
    let (first, tail) = body.split_first()?;
    let within = if word(first, "DECLARE") {
        state.declarations = true;
        declaration_value(tail).map(|at| at + 1)
    } else if word(first, "BEGIN") {
        state.declarations = false;
        value_offset(state, tail).map(|at| at + 1)
    } else if word(first, "END") {
        state.declarations = false;
        None
    } else if state.declarations {
        declaration_value(body)
    } else if ["ELSE", "LOOP", "EXCEPTION"]
        .iter()
        .any(|name| word(first, name))
    {
        value_offset(state, tail).map(|at| at + 1)
    } else if ["IF", "ELSIF", "WHEN", "CASE"]
        .iter()
        .any(|name| word(first, name))
    {
        after_boundary(state, body, "THEN")
    } else if ["FOR", "WHILE", "FOREACH"]
        .iter()
        .any(|name| word(first, name))
    {
        after_boundary(state, body, "LOOP")
    } else {
        let at = assignment::operator(body)?;
        assignment::target(&body[..at]).then_some(at + 1)
    };
    within.map(|at| offset + at)
}

fn after_boundary(state: &mut BodyState, body: &[&Token], boundary_word: &str) -> Option<usize> {
    let at = boundary(body, boundary_word)? + 1;
    value_offset(state, &body[at..]).map(|value| at + value)
}

fn declaration_value(body: &[&Token]) -> Option<usize> {
    declaration::matches(body).then_some(())?;
    Some(declaration::initializer(body.get(1..)?)? + 2)
}
