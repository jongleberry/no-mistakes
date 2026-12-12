use super::{assignment, commands, word};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

pub(super) fn matches(code: &[&Token]) -> bool {
    if code.len() < 2
        || !matches!(code[0], Token::Word(word) if crate::source::plpgsql_label_word(word))
    {
        return false;
    }
    let tail = &code[1..];
    if tail.first().is_some_and(|token| word(token, "ALIAS")) {
        return tail.len() == 3 && word(tail[1], "FOR") && matches!(tail[2], Token::Placeholder(_));
    }
    if let Some(cursor_at) = cursor_position(tail) {
        return cursor(tail, cursor_at);
    }
    let (datatype, initializer) = match initializer(tail) {
        Some(at) => (&tail[..at], Some(&tail[at + 1..])),
        None => (tail, None),
    };
    type_shape(datatype) && initializer.is_none_or(assignment::expression)
}

fn cursor_position(tail: &[&Token]) -> Option<usize> {
    let at = match tail {
        [no, scroll, ..] if word(no, "NO") && word(scroll, "SCROLL") => 2,
        [scroll, ..] if word(scroll, "SCROLL") => 1,
        _ => 0,
    };
    (tail.get(at).is_some_and(|token| word(token, "CURSOR"))
        && !matches!(tail.get(at + 1), Some(Token::Period | Token::Mod)))
    .then_some(at)
}

pub(super) fn initializer(tail: &[&Token]) -> Option<usize> {
    if cursor_position(tail).is_some() {
        return None;
    }
    tail.iter().enumerate().find_map(|(at, token)| {
        (matches!(token, Token::Assignment | Token::Eq)
            || word(token, "DEFAULT")
                && !matches!(tail[..at].last(), Some(Token::Period))
                && !matches!(tail.get(at + 1), Some(Token::Period | Token::Mod)))
        .then_some(at)
    })
}

fn cursor(tail: &[&Token], cursor: usize) -> bool {
    let tail = &tail[cursor + 1..];
    let Some(start) = cursor_query_start(tail) else {
        return false;
    };
    let args = &tail[..start - 1];
    let args_valid = args.is_empty()
        || args.len() >= 3
            && matches!(args.first(), Some(Token::LParen))
            && matches!(args.last(), Some(Token::RParen))
            && assignment::comma_parts(&args[1..args.len() - 1])
                .is_some_and(|parts| parts.into_iter().all(matches));
    args_valid && commands::query(&tail[start..])
}

pub(super) fn cursor_query(code: &[&Token]) -> Option<usize> {
    let tail = code.get(1..)?;
    let start = cursor_position(tail)? + 2;
    Some(start + cursor_query_start(&code[start..])?)
}

fn cursor_query_start(tail: &[&Token]) -> Option<usize> {
    crate::parse::procedural_boundary::find(tail.iter().copied().enumerate(), "FOR")
        .into_iter()
        .chain(crate::parse::procedural_boundary::find(
            tail.iter().copied().enumerate(),
            "IS",
        ))
        .min()
        .map(|at| at + 1)
}

fn type_shape(code: &[&Token]) -> bool {
    let mut code = code;
    if code.first().is_some_and(|token| word(token, "CONSTANT")) {
        code = &code[1..];
    }
    if code.len() >= 2 && word(code[code.len() - 2], "NOT") && word(code[code.len() - 1], "NULL") {
        code = &code[..code.len() - 2];
    }
    if let Some(collate) = code.iter().position(|token| word(token, "COLLATE")) {
        let name = &code[collate + 1..];
        if name.is_empty()
            || !name
                .split(|token| matches!(token, Token::Period))
                .all(|part| part.len() == 1 && matches!(part[0], Token::Word(_)))
        {
            return false;
        }
        code = &code[..collate];
    }
    if code.is_empty() {
        return false;
    }
    if code.len() >= 3
        && matches!(code[code.len() - 2], Token::Mod)
        && (word(code[code.len() - 1], "TYPE") || word(code[code.len() - 1], "ROWTYPE"))
    {
        return code[..code.len() - 2]
            .split(|token| matches!(token, Token::Period))
            .all(|part| part.len() == 1 && matches!(part[0], Token::Word(_)));
    }
    let tokens = code.iter().map(|token| (**token).clone()).collect();
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens(tokens);
    parser.parse_data_type().is_ok() && parser.peek_token().token == Token::EOF
}
