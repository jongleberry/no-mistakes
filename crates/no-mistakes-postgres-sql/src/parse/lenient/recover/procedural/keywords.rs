use super::{assignment, word, wrapper};
use sqlparser::tokenizer::Token;

fn loop_control(blocks: &[wrapper::Block], mut tail: &[&Token], is_exit: bool) -> bool {
    let target = tail
        .first()
        .filter(|token| !word(token, "WHEN"))
        .and_then(|token| super::labels::closing_name(token));
    let valid_target = if let Some(target) = target {
        tail = &tail[1..];
        blocks
            .iter()
            .rev()
            .find_map(|block| match block {
                wrapper::Block::Loop(Some(label)) if *label == target => Some(true),
                wrapper::Block::Begin(Some(label), _) if *label == target => Some(is_exit),
                _ => None,
            })
            .unwrap_or(false)
    } else {
        blocks
            .iter()
            .any(|block| matches!(block, wrapper::Block::Loop(_)))
    };
    valid_target && (tail.is_empty() || word(tail[0], "WHEN") && assignment::expression(&tail[1..]))
}

pub(super) fn keyword_statement(
    blocks: &[wrapper::Block],
    first: &Token,
    code: &[&Token],
    do_body: bool,
) -> Option<bool> {
    let raise = word(first, "RAISE");
    let assert = word(first, "ASSERT");
    let is_exit = word(first, "EXIT");
    let is_loop_control = is_exit || word(first, "CONTINUE");
    let is_return = word(first, "RETURN");
    if (raise || assert || is_loop_control || is_return)
        && matches!(
            code.get(1),
            Some(Token::Assignment | Token::Eq | Token::Period | Token::LBracket)
        )
        && assignment::matches(code)
    {
        return Some(true);
    }
    if raise {
        return Some(super::raise::matches(&code[1..]));
    }
    if assert {
        return Some(assignment::comma_parts(&code[1..]).is_some_and(|parts| {
            matches!(parts.len(), 1 | 2) && parts.into_iter().all(assignment::expression)
        }));
    }
    if is_loop_control {
        return Some(loop_control(blocks, &code[1..], is_exit));
    }
    is_return.then(|| match &code[1..] {
        [] => true,
        _ if do_body => false,
        [next, expression @ ..] if word(next, "NEXT") => {
            expression.is_empty() || assignment::expression(expression)
        }
        expression => assignment::expression(expression),
    })
}
