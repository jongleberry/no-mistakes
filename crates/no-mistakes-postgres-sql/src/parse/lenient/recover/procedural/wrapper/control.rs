use super::super::{assignment, boundary, word};
use super::Block;
use sqlparser::tokenizer::Token;

pub(in super::super) fn case_header(code: &[&Token]) -> Option<(usize, bool)> {
    let when = boundary(code, "WHEN")?;
    let simple = when > 1;
    if simple && !assignment::expression(&code[1..when]) {
        return None;
    }
    let then = boundary(&code[when..], "THEN")?;
    case_arm_valid(&code[when + 1..when + then], simple).then_some((when + then, simple))
}

pub(in super::super) fn case_arm_valid(tokens: &[&Token], simple: bool) -> bool {
    if simple {
        assignment::comma_parts(tokens)
            .is_some_and(|parts| !parts.is_empty() && parts.into_iter().all(assignment::expression))
    } else {
        assignment::expression(tokens)
    }
}

pub(in super::super) fn exception_conditions(tokens: &[&Token]) -> bool {
    !tokens.is_empty()
        && tokens
            .split(|token| word(token, "OR"))
            .all(|part| match part {
                [token @ Token::Word(name)] => {
                    super::super::conditions::valid(token, true)
                        && !sqlstate_keyword(part[0])
                        && !(name.quote_style.is_some()
                            && name.value.eq_ignore_ascii_case("sqlstate"))
                }
                [kw, literal @ ..] if sqlstate_keyword(kw) => string_literal_at(literal)
                    .is_some_and(|(used, value)| used == literal.len() && valid_sqlstate(value)),
                _ => false,
            })
}

pub(in super::super) fn sqlstate_keyword(token: &Token) -> bool {
    word(token, "SQLSTATE")
        || matches!(token, Token::Word(name) if name.quote_style == Some('"') && name.value == "sqlstate")
}

pub(in super::super) fn string_literal_at<'a>(tokens: &[&'a Token]) -> Option<(usize, &'a str)> {
    let first = *tokens.first()?;
    let value = match first {
        Token::SingleQuotedString(value) | Token::EscapedStringLiteral(value) => value.as_str(),
        Token::DollarQuotedString(value) => value.value.as_str(),
        _ => return None,
    };
    Some((1, value))
}

pub(in super::super) fn valid_sqlstate(value: &str) -> bool {
    value.len() == 5
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_uppercase())
}

pub(in super::super) fn when_condition(tokens: &[&Token], block: Option<&Block>) -> bool {
    match block {
        Some(Block::Case {
            has_else: false,
            simple,
        }) => case_arm_valid(tokens, *simple),
        Some(Block::Begin(_, true)) => exception_conditions(tokens),
        None => case_arm_valid(tokens, true) || exception_conditions(tokens),
        _ => false,
    }
}

pub(super) fn after_branch<'a>(
    first: &Token,
    rest: &'a [&'a Token],
    code: &'a [&'a Token],
    end: usize,
    blocks: &mut [Block],
) -> Option<Option<&'a [&'a Token]>> {
    if word(first, "ELSE") {
        let Some(Block::If(has_else) | Block::Case { has_else, .. }) = blocks.last_mut() else {
            return Some(None);
        };
        if *has_else {
            return Some(None);
        }
        *has_else = true;
        return Some(Some(rest));
    }
    if word(first, "EXCEPTION") {
        let Some(Block::Begin(_, in_exception)) = blocks.last_mut() else {
            return Some(None);
        };
        if *in_exception || !rest.first().is_some_and(|token| word(token, "WHEN")) {
            return Some(None);
        }
        *in_exception = true;
        return Some(Some(rest));
    }
    if word(first, "ELSIF") || word(first, "ELSEIF") || word(first, "WHEN") {
        let header = &code[..end];
        let elsif = word(first, "ELSIF") || word(first, "ELSEIF");
        let next = boundary(header, "THEN")
            .filter(|&at| {
                let condition = &header[1..at];
                if elsif {
                    matches!(blocks.last(), Some(Block::If(false)))
                        && assignment::expression(condition)
                } else {
                    when_condition(condition, blocks.last())
                }
            })
            .map(|at| &code[at + 1..]);
        return Some(next);
    }
    None
}

pub(super) fn after_control<'a>(
    first: &Token,
    rest: &'a [&'a Token],
    code: &'a [&'a Token],
    end: usize,
    opening: Option<String>,
    blocks: &mut Vec<Block>,
) -> Option<Option<&'a [&'a Token]>> {
    let (marker, block) = if word(first, "IF") {
        ("THEN", Some(Block::If(false)))
    } else if word(first, "CASE") {
        let header = &code[..end];
        let next = case_header(header).map(|(then, simple)| {
            blocks.push(Block::Case {
                has_else: false,
                simple,
            });
            &code[then + 1..]
        });
        return Some(next);
    } else if ["FOR", "FOREACH", "WHILE"]
        .iter()
        .any(|kind| word(first, kind))
    {
        ("LOOP", Some(Block::Loop(opening)))
    } else if word(first, "LOOP") {
        blocks.push(Block::Loop(opening));
        return Some(Some(rest));
    } else {
        return None;
    };
    let next = boundary(&code[..end], marker)
        .filter(|&at| !word(first, "IF") || assignment::expression(&code[1..at]))
        .map(|at| {
            blocks.extend(block);
            &code[at + 1..]
        });
    Some(next)
}
