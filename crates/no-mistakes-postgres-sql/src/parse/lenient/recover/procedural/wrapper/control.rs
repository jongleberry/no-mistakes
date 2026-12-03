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

fn case_arm_valid(tokens: &[&Token], simple: bool) -> bool {
    if simple {
        assignment::comma_parts(tokens)
            .is_some_and(|parts| !parts.is_empty() && parts.into_iter().all(assignment::expression))
    } else {
        assignment::expression(tokens)
    }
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
    if word(first, "ELSIF") || word(first, "WHEN") {
        let header = &code[..next_semicolon(code)];
        let next = boundary(header, "THEN")
            .filter(|&at| match (word(first, "ELSIF"), blocks.last()) {
                (true, Some(Block::If(false))) => assignment::expression(&header[1..at]),
                (
                    false,
                    Some(Block::Case {
                        has_else: false,
                        simple,
                    }),
                ) => case_arm_valid(&header[1..at], *simple),
                (false, Some(Block::Begin(_, true))) => at > 1,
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
