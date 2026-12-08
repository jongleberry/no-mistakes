use super::{assignment, word, wrapper};
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::borrow::Cow;

const LEVELS: [&str; 6] = ["DEBUG", "LOG", "INFO", "NOTICE", "WARNING", "EXCEPTION"];
const OPTIONS: [&str; 9] = [
    "MESSAGE",
    "DETAIL",
    "HINT",
    "ERRCODE",
    "COLUMN",
    "CONSTRAINT",
    "DATATYPE",
    "TABLE",
    "SCHEMA",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum RaiseHead {
    None,
    Message,
    Code,
}

pub(in super::super) fn invalid_standalone_raise(tokens: &[TokenWithSpan]) -> bool {
    let Some((at, first)) = tokens
        .iter()
        .enumerate()
        .find(|(_, token)| !matches!(token.token, Token::Whitespace(_)))
    else {
        return false;
    };
    word(&first.token, "RAISE")
        && super::ranges::code_tokens(&tokens[at + 1..]).is_none_or(|code| {
            let args: Vec<_> = code.iter().map(Cow::as_ref).collect();
            !matches(&args)
        })
}

pub(super) fn matches(mut rest: &[&Token]) -> bool {
    if rest.is_empty() {
        return true;
    }
    if rest
        .first()
        .is_some_and(|token| LEVELS.iter().any(|level| word(token, level)))
    {
        rest = &rest[1..];
        if rest.is_empty() {
            return false;
        }
    }
    let using_at =
        crate::parse::procedural_boundary::find(rest.iter().copied().enumerate(), "USING");
    let (head, using) = match using_at {
        Some(at) => (&rest[..at], Some(&rest[at + 1..])),
        None => (rest, None),
    };
    let Some(kind) = head_kind(head, using.is_some()) else {
        return false;
    };
    using.is_none_or(|tail| valid_using(tail, kind))
}

fn head_kind(head: &[&Token], has_using: bool) -> Option<RaiseHead> {
    if head.is_empty() {
        return has_using.then_some(RaiseHead::None);
    }
    if let Some((used, format)) = wrapper::string_literal_at(head) {
        let placeholders = format_placeholders(format);
        return match &head[used..] {
            [] if placeholders == 0 => Some(RaiseHead::Message),
            [Token::Comma, params @ ..] if !params.is_empty() => assignment::comma_parts(params)
                .filter(|parts| parts.len() == placeholders)
                .filter(|parts| parts.iter().all(|part| assignment::expression(part)))
                .map(|_| RaiseHead::Message),
            _ => None,
        };
    }
    if head
        .first()
        .is_some_and(|token| wrapper::sqlstate_keyword(token))
    {
        return wrapper::string_literal_at(&head[1..])
            .is_some_and(|(used, value)| 1 + used == head.len() && wrapper::valid_sqlstate(value))
            .then_some(RaiseHead::Code);
    }
    match head {
        [token @ Token::Word(condition)]
            if super::conditions::valid(token, false)
                && !(condition.quote_style.is_some()
                    && condition.value.eq_ignore_ascii_case("sqlstate")) =>
        {
            Some(RaiseHead::Code)
        }
        _ => None,
    }
}

fn format_placeholders(format: &str) -> usize {
    let mut bytes = format.bytes().peekable();
    let mut count = 0;
    while let Some(byte) = bytes.next() {
        if byte == b'%' && bytes.next_if_eq(&b'%').is_none() {
            count += 1;
        }
    }
    count
}

fn valid_using(tail: &[&Token], kind: RaiseHead) -> bool {
    let Some(parts) = assignment::comma_parts(tail) else {
        return false;
    };
    if parts.is_empty() {
        return false;
    }
    let mut seen = [false; OPTIONS.len()];
    for part in parts {
        let [Token::Word(opt), sep, expr @ ..] = part else {
            return false;
        };
        if opt.quote_style.is_some()
            || !matches!(sep, Token::Eq | Token::Assignment)
            || expr.is_empty()
            || !assignment::expression(expr)
        {
            return false;
        }
        let Some(index) = OPTIONS
            .iter()
            .position(|name| opt.value.eq_ignore_ascii_case(name))
        else {
            return false;
        };
        if seen[index]
            || (index == 0 && kind == RaiseHead::Message)
            || (index == 3 && kind == RaiseHead::Code)
        {
            return false;
        }
        seen[index] = true;
    }
    true
}
