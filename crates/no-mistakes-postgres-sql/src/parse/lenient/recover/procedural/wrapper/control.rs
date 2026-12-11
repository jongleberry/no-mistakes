use super::super::{assignment, boundary, word};
use super::{Block, Part};
use sqlparser::tokenizer::Token;

pub(in super::super) fn case_header(code: &[&Token]) -> Option<(usize, bool)> {
    case_header_parts(code).map(|(then, _, simple)| (then, simple))
}

fn case_header_parts(code: &[&Token]) -> Option<(usize, usize, bool)> {
    let when = boundary(code, "WHEN")?;
    let simple = when > 1;
    if simple && !assignment::expression(&code[1..when]) {
        return None;
    }
    let then = boundary(&code[when..], "THEN")?;
    case_arm_valid(&code[when + 1..when + then], simple).then_some((when + then, when, simple))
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
                    super::super::conditions::valid(name, true)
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

type Step = Option<Option<(usize, Option<Part>)>>;

impl Part {
    pub(super) fn with_loop_projection(self, loop_in_chunk: &mut bool) -> Self {
        match self {
            Self::Condition { .. } => Self::Condition {
                project: *loop_in_chunk,
            },
            Self::Loop => {
                *loop_in_chunk = true;
                Self::Loop
            }
            part => part,
        }
    }
}

pub(super) fn next_step(
    first: &Token,
    rest: &[&Token],
    header: &[&Token],
    opening: Option<String>,
    blocks: &mut Vec<Block>,
) -> Step {
    if assignment::starts_assignment(header) {
        return None;
    }
    after_branch(first, rest, header, blocks)
        .or_else(|| after_control(first, header, opening, blocks))
}

fn after_branch(first: &Token, rest: &[&Token], header: &[&Token], blocks: &mut [Block]) -> Step {
    if word(first, "ELSE") {
        let Some(Block::If(has_else) | Block::Case { has_else, .. }) = blocks.last_mut() else {
            return Some(None);
        };
        if *has_else {
            return Some(None);
        }
        *has_else = true;
        return Some(Some((1, None)));
    }
    if word(first, "EXCEPTION") {
        let Some(Block::Begin(_, in_exception)) = blocks.last_mut() else {
            return Some(None);
        };
        if *in_exception || !rest.first().is_some_and(|token| word(token, "WHEN")) {
            return Some(None);
        }
        *in_exception = true;
        return Some(Some((1, None)));
    }
    let elsif = word(first, "ELSIF") || word(first, "ELSEIF");
    if !elsif && !word(first, "WHEN") {
        return None;
    }
    Some(boundary(header, "THEN").and_then(|at| {
        let condition = &header[1..at];
        if elsif {
            (matches!(blocks.last(), Some(Block::If(false))) && assignment::expression(condition))
                .then_some((at + 1, Some(Part::Condition { project: false })))
        } else {
            when_condition(condition, blocks.last()).then_some((
                at + 1,
                matches!(blocks.last(), Some(Block::Case { .. })).then_some(Part::CaseArm),
            ))
        }
    }))
}

fn after_control(
    first: &Token,
    header: &[&Token],
    opening: Option<String>,
    blocks: &mut Vec<Block>,
) -> Step {
    let (marker, block, part) = if word(first, "IF") {
        ("THEN", Block::If(false), Part::Condition { project: false })
    } else if word(first, "CASE") {
        return Some(case_header_parts(header).map(|(then, when, simple)| {
            blocks.push(Block::Case {
                has_else: false,
                simple,
            });
            (then + 1, Some(Part::Case { when }))
        }));
    } else if ["FOR", "FOREACH", "WHILE"]
        .iter()
        .any(|kind| word(first, kind))
    {
        ("LOOP", Block::Loop(opening), Part::Loop)
    } else if word(first, "LOOP") {
        blocks.push(Block::Loop(opening));
        return Some(Some((1, Some(Part::Loop))));
    } else {
        return None;
    };
    Some(
        boundary(header, marker)
            .filter(|&at| !word(first, "IF") || assignment::expression(&header[1..at]))
            .map(|at| {
                blocks.push(block);
                (at + 1, Some(part))
            }),
    )
}
