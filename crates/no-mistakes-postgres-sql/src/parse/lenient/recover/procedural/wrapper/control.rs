use super::super::{assignment, boundary, word};
use super::{next_semicolon, Block};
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
                [Token::Word(name)] => {
                    crate::source::plpgsql_label_word(name) && !word(part[0], "SQLSTATE")
                }
                [kw, literal @ ..] if word(kw, "SQLSTATE") => string_literal_at(literal)
                    .is_some_and(|(used, value)| used == literal.len() && valid_sqlstate(value)),
                _ => false,
            })
}

pub(in super::super) fn string_literal_at<'a>(tokens: &[&'a Token]) -> Option<(usize, &'a str)> {
    let first = *tokens.first()?;
    let value = match first {
        Token::SingleQuotedString(value)
        | Token::EscapedStringLiteral(value)
        | Token::UnicodeStringLiteral(value) => value.as_str(),
        Token::DollarQuotedString(value) => value.value.as_str(),
        _ => return None,
    };
    if matches!(first, Token::UnicodeStringLiteral(_))
        && tokens.get(1).is_some_and(|token| word(token, "UESCAPE"))
    {
        let Some(Token::SingleQuotedString(escape)) = tokens.get(2) else {
            return None;
        };
        crate::parse::unicode_decode::escape_char(escape)?;
        return Some((3, value));
    }
    Some((1, value))
}

pub(in super::super) fn valid_sqlstate(value: &str) -> bool {
    value.len() == 5
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_uppercase())
}

pub(super) fn after_branch<'a>(
    first: &Token,
    rest: &'a [&'a Token],
    code: &'a [&'a Token],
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
        let header = &code[..next_semicolon(code)];
        let elsif = word(first, "ELSIF") || word(first, "ELSEIF");
        let next = boundary(header, "THEN")
            .filter(|&at| match (elsif, blocks.last()) {
                (true, Some(Block::If(false))) => assignment::expression(&header[1..at]),
                (
                    false,
                    Some(Block::Case {
                        has_else: false,
                        simple,
                    }),
                ) => case_arm_valid(&header[1..at], *simple),
                (false, Some(Block::Begin(_, true))) => exception_conditions(&header[1..at]),
                _ => false,
            })
            .map(|at| &code[at + 1..]);
        return Some(next);
    }
    None
}

pub(super) fn after_control<'a>(
    code: &'a [&'a Token],
    opening: Option<String>,
    blocks: &mut Vec<Block>,
) -> Option<Option<&'a [&'a Token]>> {
    let [first, rest @ ..] = code else {
        return None;
    };
    let (marker, block) = if word(first, "IF") {
        ("THEN", Some(Block::If(false)))
    } else if word(first, "CASE") {
        let header = &code[..next_semicolon(code)];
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
    let next = boundary(&code[..next_semicolon(code)], marker)
        .filter(|&at| !word(first, "IF") || assignment::expression(&code[1..at]))
        .map(|at| {
            blocks.extend(block);
            &code[at + 1..]
        });
    Some(next)
}
