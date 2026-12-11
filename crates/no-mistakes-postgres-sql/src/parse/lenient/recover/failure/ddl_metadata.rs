//! Complete, deliberately narrow PostgreSQL 17 DDL grammars missing in sqlparser.
//! These remain unsupported statements, rather than fabricated schema facts.
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
mod catalog;
mod create;
mod cursor;
mod data_type;
mod definitions;
mod event;
mod regress_alter;
mod regress_create;
mod regress_objects;
use cursor::Cursor;

fn strip_tokens(tokens: &[TokenWithSpan]) -> Vec<TokenWithSpan> {
    let mut code: Vec<_> = tokens
        .iter()
        .filter(|t| !matches!(t.token, Token::Whitespace(_) | Token::EOF))
        .cloned()
        .collect();
    if code.last().is_some_and(|t| t.token == Token::SemiColon) {
        code.pop();
    }
    code
}

fn matches_grammar(code: &[TokenWithSpan], f: fn(&mut Cursor<'_>) -> bool) -> bool {
    let mut cursor =
        Cursor(Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.to_vec()));
    f(&mut cursor) && cursor.0.peek_token().token == Token::EOF
}

pub(super) fn routine_drop(
    tokens: &[TokenWithSpan],
) -> Option<Option<std::collections::BTreeSet<String>>> {
    let mut prefix = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)));
    if !["DROP", "ROUTINE"].into_iter().all(|keyword| {
        matches!(prefix.next().map(|token| &token.token),
            Some(Token::Word(word)) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(keyword))
    }) {
        return None;
    }
    let mut cursor =
        Cursor(Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(strip_tokens(tokens)));
    cursor.words(&["DROP", "ROUTINE"]);
    let schemas = catalog::drop::routine_schemas(&mut cursor)?;
    (cursor.0.peek_token().token == Token::EOF).then_some(schemas)
}

pub(super) fn valid(tokens: &[TokenWithSpan]) -> bool {
    let code = strip_tokens(tokens);
    let parse = |f| matches_grammar(&code, f);
    parse(event::parse)
        || parse(definitions::parse)
        || parse(catalog::parse)
        || parse(create::parse)
        || parse(regress_alter::parse)
        || parse(regress_objects::parse)
        || parse(regress_create::parse)
        || regress_create::valid_native(&code)
}

pub(super) fn preserves_table_presence(tokens: &[TokenWithSpan]) -> bool {
    matches_grammar(&strip_tokens(tokens), regress_alter::parse_column_options)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "ddl_metadata/regress_create_tests.rs"]
mod regress_create_tests;
