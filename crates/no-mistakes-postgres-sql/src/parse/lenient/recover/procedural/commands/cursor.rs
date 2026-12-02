use super::super::boundary;
use super::{assignment, query, word, Token};

pub(super) fn cursor_name(token: &Token) -> bool {
    matches!(token, Token::Word(_))
}

pub(super) fn open(code: &[&Token]) -> bool {
    let Some(name) = code.first() else {
        return false;
    };
    if !cursor_name(name) {
        return false;
    }
    if code.len() == 1 {
        return true;
    }
    let mut tail = &code[1..];
    if bound_cursor_args(code).is_some() {
        return true;
    }
    if tail.first().is_some_and(|token| word(token, "NO")) {
        if !tail.get(1).is_some_and(|token| word(token, "SCROLL")) {
            return false;
        }
        tail = &tail[1..];
    }
    if tail.first().is_some_and(|token| word(token, "SCROLL")) {
        tail = &tail[1..];
    }
    if tail.first().is_some_and(|token| word(token, "FOR")) {
        return query(&tail[1..]) || static_execute(&tail[1..]);
    }
    false
}

pub(in super::super) fn bound_cursor_args<'a>(code: &'a [&'a Token]) -> Option<&'a [&'a Token]> {
    let [name, Token::LParen, args @ .., Token::RParen] = code else {
        return None;
    };
    (cursor_name(name)
        && (args.is_empty()
            || assignment::comma_parts(args)?
                .into_iter()
                .all(|arg| assignment::expression(cursor_arg_value(arg)))))
    .then_some(args)
}

pub(in super::super) fn cursor_arg_value<'a>(arg: &'a [&'a Token]) -> &'a [&'a Token] {
    match arg {
        [Token::Word(_), Token::Assignment | Token::RArrow, value @ ..] => value,
        _ => arg,
    }
}

pub(super) fn static_execute(code: &[&Token]) -> bool {
    if !code.first().is_some_and(|token| word(token, "EXECUTE"))
        || !matches!(
            code.get(1),
            Some(
                Token::SingleQuotedString(_)
                    | Token::DollarQuotedString(_)
                    | Token::EscapedStringLiteral(_)
                    | Token::UnicodeStringLiteral(_)
            )
        )
    {
        return false;
    }
    code.len() == 2
        || code.get(2).is_some_and(|token| word(token, "USING"))
            && assignment::comma_parts(&code[3..])
                .is_some_and(|parts| parts.into_iter().all(assignment::expression))
}

pub(super) fn fetch(code: &[&Token]) -> bool {
    let Some(into) = boundary(code, "INTO") else {
        return false;
    };
    let source = &code[..into];
    let target = &code[into + 1..];
    cursor_source(source)
        && assignment::comma_parts(target)
            .is_some_and(|parts| parts.into_iter().all(assignment::target))
}

pub(super) fn cursor_move(code: &[&Token]) -> bool {
    cursor_source(code)
}

fn cursor_source(code: &[&Token]) -> bool {
    let Some(name) = code.last() else {
        return false;
    };
    if !cursor_name(name) {
        return false;
    }
    let direction = cursor_direction(code);
    direction.is_empty()
        || direction.len() == 1
            && [
                "NEXT", "PRIOR", "FIRST", "LAST", "ALL", "FORWARD", "BACKWARD",
            ]
            .iter()
            .any(|name| word(direction[0], name))
        || cursor_count(code).is_some_and(|(_, count)| assignment::expression(count))
}

fn cursor_direction<'a>(code: &'a [&'a Token]) -> &'a [&'a Token] {
    let direction = &code[..code.len().saturating_sub(1)];
    if direction
        .last()
        .is_some_and(|token| word(token, "FROM") || word(token, "IN"))
    {
        return &direction[..direction.len() - 1];
    }
    direction
}

pub(in super::super) fn cursor_count<'a>(
    code: &'a [&'a Token],
) -> Option<(usize, &'a [&'a Token])> {
    let direction = cursor_direction(code);
    let [first, count @ ..] = direction else {
        return None;
    };
    if ["ABSOLUTE", "RELATIVE", "FORWARD", "BACKWARD"]
        .iter()
        .any(|name| word(first, name))
    {
        return (!count.is_empty()).then_some((1, count));
    }
    (!["NEXT", "PRIOR", "FIRST", "LAST", "ALL", "TO"]
        .iter()
        .any(|name| word(first, name)))
    .then_some((0, direction))
}
