use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(crate) fn if_exists(tokens: &[TokenWithSpan]) -> bool {
    let mut code = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)));
    ["ALTER", "INDEX", "IF", "EXISTS"]
        .into_iter()
        .all(|keyword| code.next().is_some_and(|token| super::word(token, keyword)))
}

pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    if !if_exists(code) {
        return None;
    }
    let rewritten = code[..2]
        .iter()
        .chain(&code[4..])
        .cloned()
        .collect::<Vec<_>>();
    let mut parser =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(rewritten.clone());
    if !matches!(parser.parse_statement().ok()?, Statement::AlterIndex { .. }) {
        return None;
    }
    (parser.peek_token().token == Token::EOF).then_some(rewritten)
}
