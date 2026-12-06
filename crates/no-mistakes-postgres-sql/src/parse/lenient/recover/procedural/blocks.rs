use super::{assignment, boundary, commands, word, wrapper, BodyState};
use sqlparser::tokenizer::Token;

impl BodyState {
    pub(super) fn control(&mut self, code: &[&Token]) -> bool {
        if self.control_depth == super::MAX_CONTROL_DEPTH {
            return false;
        }
        self.control_depth += 1;
        let valid = self.control_inner(code);
        self.control_depth -= 1;
        valid
    }

    pub(super) fn close_block(&mut self, rest: &[&Token]) -> bool {
        let Some(end) = wrapper::ending(rest) else {
            return false;
        };
        let Some(open) = self.blocks.last().cloned() else {
            return true;
        };
        let matched = wrapper::matches_end(open, end);
        if matched {
            self.blocks.pop();
        }
        matched
    }

    pub(super) fn control_branch(
        &mut self,
        first: &Token,
        code: &[&Token],
        opening: Option<String>,
    ) -> Option<bool> {
        if word(first, "ELSE") {
            if !self.blocks.is_empty() {
                let Some(wrapper::Block::If(has_else) | wrapper::Block::Case { has_else, .. }) =
                    self.blocks.last_mut()
                else {
                    return Some(false);
                };
                if *has_else {
                    return Some(false);
                }
                *has_else = true;
            }
            return Some(code.len() == 1 || self.control(&code[1..]));
        }
        if word(first, "EXCEPTION") {
            if !code.get(1).is_some_and(|token| word(token, "WHEN")) {
                return Some(false);
            }
            if !self.blocks.is_empty() {
                let Some(wrapper::Block::Begin(_, in_exception)) = self.blocks.last_mut() else {
                    return Some(false);
                };
                if *in_exception {
                    return Some(false);
                }
                *in_exception = true;
                return Some(self.control(&code[1..]));
            }
            let handler = &code[1..];
            return Some(boundary(handler, "THEN").is_some_and(|at| {
                wrapper::exception_conditions(&handler[1..at])
                    && (at + 1 == handler.len() || self.control(&handler[at + 1..]))
            }));
        }
        if word(first, "CASE") {
            let header = wrapper::case_header(code);
            let simple = header.map_or_else(
                || boundary(code, "WHEN").is_some_and(|when| when > 1),
                |(_, simple)| simple,
            );
            self.blocks.push(wrapper::Block::Case {
                has_else: false,
                simple,
            });
            return Some(
                header.is_some_and(|(at, _)| at + 1 == code.len() || self.control(&code[at + 1..])),
            );
        }
        if word(first, "IF") || word(first, "ELSIF") || word(first, "ELSEIF") {
            let is_if = word(first, "IF");
            if !is_if
                && !self.blocks.is_empty()
                && !matches!(self.blocks.last(), Some(wrapper::Block::If(false)))
            {
                return Some(false);
            }
            if is_if {
                self.blocks.push(wrapper::Block::If(false));
            }
            let Some(at) = boundary(code, "THEN") else {
                // Retain a nested loop boundary after a missing THEN without clearing the header failure.
                if is_if {
                    self.track_loop_after_incomplete_if(code);
                }
                return Some(false);
            };
            let action_valid = at + 1 == code.len() || self.control(&code[at + 1..]);
            return Some(assignment::expression(&code[1..at]) && action_valid);
        }
        if word(first, "WHEN") {
            return Some(boundary(code, "THEN").is_some_and(|at| {
                let valid = match self.blocks.last() {
                    Some(wrapper::Block::Case {
                        has_else: false,
                        simple,
                    }) => wrapper::case_arm_valid(&code[1..at], *simple),
                    Some(wrapper::Block::Begin(_, true)) => {
                        wrapper::exception_conditions(&code[1..at])
                    }
                    None => {
                        wrapper::case_arm_valid(&code[1..at], false)
                            || wrapper::exception_conditions(&code[1..at])
                    }
                    _ => false,
                };
                valid && (at + 1 == code.len() || self.control(&code[at + 1..]))
            }));
        }
        if ["FOR", "WHILE", "FOREACH"]
            .iter()
            .any(|kind| word(first, kind))
        {
            return Some(boundary(code, "LOOP").is_some_and(|at| {
                self.blocks.push(wrapper::Block::Loop(opening));
                let header_valid = if word(first, "FOR") {
                    commands::for_header(&code[..at])
                } else if word(first, "WHILE") {
                    assignment::expression(&code[1..at])
                } else {
                    commands::foreach_header(&code[..at])
                };
                let action_valid = at + 1 == code.len()
                    || self.control(&code[at + 1..])
                    || commands::dml(&code[at + 1..]);
                header_valid && action_valid
            }));
        }
        if word(first, "LOOP") {
            self.blocks.push(wrapper::Block::Loop(opening));
            return Some(code.len() == 1 || self.control(&code[1..]));
        }
        None
    }
    fn track_loop_after_incomplete_if(&mut self, code: &[&Token]) {
        if let Some(at) = boundary(code, "FOR") {
            self.control(&code[at..]);
        }
    }
}

pub(super) fn loop_control(mut tail: &[&Token]) -> bool {
    if tail
        .first()
        .is_some_and(|token| !word(token, "WHEN") && super::label(token))
    {
        tail = &tail[1..];
    }
    tail.is_empty() || word(tail[0], "WHEN") && assignment::expression(&tail[1..])
}

pub(super) fn keyword_statement(first: &Token, code: &[&Token], do_body: bool) -> Option<bool> {
    let raise = word(first, "RAISE");
    let assert = word(first, "ASSERT");
    let is_loop_control = word(first, "EXIT") || word(first, "CONTINUE");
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
        return Some(loop_control(&code[1..]));
    }
    word(first, "RETURN").then(|| match &code[1..] {
        [] => true,
        _ if do_body => false,
        [next, expression @ ..] if word(next, "NEXT") => {
            expression.is_empty() || assignment::expression(expression)
        }
        expression => assignment::expression(expression),
    })
}
