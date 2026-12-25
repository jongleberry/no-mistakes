//! Locate the existing guarded schema/DML suffix without changing recovery semantics.
use super::super::{keyword_of, next_non_ws, pg_ast};
mod utility;
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::{keywords::Keyword, tokenizer::Token};
use utility::utility_start;

mod statement;
pub(super) use statement::recover;
pub(super) fn start_in(tokens: &[Token], procedural_body: bool, after_loop: bool) -> Option<usize> {
    (0..tokens.len()).find_map(|index| ddl_start_at(tokens, index, procedural_body, after_loop))
}
fn ddl_start_at(
    tokens: &[Token],
    index: usize,
    procedural_body: bool,
    after_loop: bool,
) -> Option<usize> {
    match keyword_of(&tokens[index]) {
        Some(Keyword::ALTER) => (follows_keyword(tokens, index, Keyword::TABLE)
            || utility_start(tokens, index, procedural_body))
        .then_some(index),
        Some(Keyword::CREATE) => create_ddl_start(tokens, index, procedural_body),
        Some(Keyword::DROP) => drop_ddl_start(tokens, index, procedural_body),
        Some(
            Keyword::TRUNCATE
            | Keyword::INSERT
            | Keyword::UPDATE
            | Keyword::DELETE
            | Keyword::MERGE,
        ) => Some(index),
        Some(Keyword::LOCK) if procedural_body && lock_statement(tokens, index) => Some(index),
        Some(Keyword::COMMIT | Keyword::ROLLBACK | Keyword::SET)
            if procedural_body
                && ((after_loop && index == 0)
                    || (index > 0 && guarded_prefix(&tokens[..index], true))) =>
        {
            Some(index)
        }
        Some(Keyword::COMMENT) if utility_start(tokens, index, procedural_body) => Some(index),
        _ => None,
    }
}
fn create_ddl_start(tokens: &[Token], index: usize, procedural_body: bool) -> Option<usize> {
    let next = next_non_ws(tokens, index + 1)?;
    match keyword_of(&tokens[next]) {
        Some(Keyword::TABLE) | Some(Keyword::INDEX) | Some(Keyword::VIEW) => Some(index),
        Some(Keyword::UNIQUE) => follows_keyword(tokens, next, Keyword::INDEX).then_some(index),
        Some(Keyword::MATERIALIZED) => {
            follows_keyword(tokens, next, Keyword::VIEW).then_some(index)
        }
        Some(Keyword::OR | Keyword::TEMP | Keyword::TEMPORARY) => {
            (modified_view_start(tokens, next) || utility_start(tokens, index, procedural_body))
                .then_some(index)
        }
        _ => utility_start(tokens, index, procedural_body).then_some(index),
    }
}
fn modified_view_start(tokens: &[Token], mut next: usize) -> bool {
    if keyword_of(&tokens[next]) == Some(Keyword::OR) {
        let Some(replace) = next_non_ws(tokens, next + 1)
            .filter(|&i| keyword_of(&tokens[i]) == Some(Keyword::REPLACE))
        else {
            return false;
        };
        let Some(after) = next_non_ws(tokens, replace + 1) else {
            return false;
        };
        next = after;
    }
    match keyword_of(&tokens[next]) {
        Some(Keyword::TEMP | Keyword::TEMPORARY) => follows_keyword(tokens, next, Keyword::VIEW),
        Some(Keyword::VIEW) => true,
        _ => false,
    }
}

fn drop_ddl_start(tokens: &[Token], index: usize, procedural_body: bool) -> Option<usize> {
    let next = next_non_ws(tokens, index + 1)?;
    match keyword_of(&tokens[next]) {
        Some(Keyword::INDEX) | Some(Keyword::TABLE) | Some(Keyword::VIEW) => Some(index),
        Some(Keyword::MATERIALIZED) => {
            follows_keyword(tokens, next, Keyword::VIEW).then_some(index)
        }
        Some(Keyword::FOREIGN | Keyword::FUNCTION | Keyword::TYPE) => {
            utility_start(tokens, index, procedural_body).then_some(index)
        }
        _ => None,
    }
}

fn follows_keyword(tokens: &[Token], after: usize, expected: Keyword) -> bool {
    next_non_ws(tokens, after + 1)
        .and_then(|index| keyword_of(&tokens[index]))
        .is_some_and(|keyword| keyword == expected)
}
/// `lock` is also a name, so it starts a statement only where one can start and
/// the rest of the chunk is a `LOCK` that PostgreSQL accepts.
fn lock_statement(tokens: &[Token], index: usize) -> bool {
    let previous = tokens[..index]
        .iter()
        .rev()
        .find(|token| !matches!(token, Token::Whitespace(_)));
    let opens = previous.is_none_or(|previous| {
        matches!(previous, Token::Word(word) if word.quote_style.is_none()
            && ["BEGIN", "THEN", "ELSE", "LOOP"]
                .iter()
                .any(|value| word.value.eq_ignore_ascii_case(value)))
    });
    if !opens {
        return false;
    }
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens(tokens[index..].to_vec());
    matches!(parser.parse_statement(), Ok(statement @ Statement::Lock(_)) if pg_ast::valid(&statement))
        && parser.peek_token().token == Token::EOF
}
fn guarded_prefix(prefix: &[Token], allow_case_when: bool) -> bool {
    let prefix = if allow_case_when {
        super::label::strip_label(prefix)
    } else {
        prefix
    };
    let Some(first) = prefix
        .iter()
        .find(|token| !matches!(token, Token::Whitespace(_)))
    else {
        return true;
    };
    let allowed: &[&str] = if allow_case_when {
        &["BEGIN", "ELSE", "IF", "ELSIF", "ELSEIF", "CASE", "WHEN"]
    } else {
        &["BEGIN", "ELSE", "IF", "ELSIF", "ELSEIF"]
    };
    if !matches!(first, Token::Word(word) if word.quote_style.is_none()
        && allowed.iter().any(|value| word.value.eq_ignore_ascii_case(value)))
    {
        return false;
    }
    let located: Vec<_> = prefix
        .iter()
        .cloned()
        .map(sqlparser::tokenizer::TokenWithSpan::wrap)
        .collect();
    super::procedural::BodyState::default().control_chunk(&located)
}
