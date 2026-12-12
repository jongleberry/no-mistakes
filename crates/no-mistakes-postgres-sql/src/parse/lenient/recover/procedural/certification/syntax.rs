use super::super::{assignment, boundary, commands, declaration, keywords, lock_values, word};
use super::super::{wrapper::Part, BodyState};
use super::query::{parsed_located_statement, parsed_perform};
use sqlparser::ast::{Expr, Statement};
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod targets;

#[derive(Default)]
pub(super) struct Effects {
    pub(super) expressions: Vec<Expr>,
    pub(super) project: bool,
    pub(super) query: Option<Statement>,
    pub(super) opaque: bool,
}

pub(super) fn effects(part: Part, code: &[&Token], located: &[&TokenWithSpan]) -> Effects {
    match part {
        Part::Condition { project } => expressions(&located[1..located.len() - 1], project),
        Part::Case { .. } | Part::CaseArm => case_expressions(part, code, located),
        Part::Loop => loop_effects(&code[..code.len() - 1], located),
        Part::Declaration => {
            let mut terms = values(located, true);
            terms.opaque |= !declaration::matches(code);
            if let Some(at) = declaration::cursor_query(code) {
                terms.query = parsed_located_statement(&located[at..]);
                terms.opaque |= terms.query.is_none();
            }
            terms
        }
        Part::Action => action_effects(code, located),
    }
}

fn case_expressions(part: Part, code: &[&Token], located: &[&TokenWithSpan]) -> Effects {
    let mut terms = Effects {
        project: true,
        ..Effects::default()
    };
    let mut when = 0;
    if let Part::Case { when: at } = part {
        when = at;
        if at > 1 {
            terms.add(&located[1..at]);
        }
    }
    terms.add_list(&code[when + 1..code.len() - 1], &located[when + 1..]);
    terms
}

fn loop_effects(code: &[&Token], located: &[&TokenWithSpan]) -> Effects {
    if code.is_empty() {
        return Effects::default();
    }
    let mut terms = values(located, false);
    let first = code[0];
    if word(first, "WHILE") {
        return terms;
    }
    let Some(into) = boundary(code, "IN") else {
        terms.opaque = true;
        return terms;
    };
    let prefix = &code[1..into];
    let targets = if word(first, "FOREACH") {
        commands::foreach_targets(prefix)
    } else {
        prefix
    };
    terms.add_list(targets, &located[1..]);
    if word(first, "FOREACH") {
        terms.opaque |= !commands::foreach_header(code);
        return terms;
    }
    terms.opaque |= commands::for_header_projection(code).is_none();
    let source = &code[into + 1..];
    if source
        .iter()
        .any(|token| super::super::ranges::marker(token))
        || commands::bound_cursor_args(source).is_some()
        || commands::cursor_reference(source)
    {
        return terms;
    }
    terms.query = parsed_located_statement(&located[into + 1..code.len()]);
    terms.opaque |= terms.query.is_none() || source.first().is_some_and(|t| word(t, "EXECUTE"));
    terms
}

fn action_effects(code: &[&Token], located: &[&TokenWithSpan]) -> Effects {
    let first = code[0];
    if let Some(at) = assignment::target_end(code) {
        let mut terms = expressions(&located[at + 1..], true);
        terms.add(&located[..at]);
        return terms;
    }
    if word(first, "PERFORM") {
        return query(parsed_perform(&located[1..]));
    }
    if word(first, "EXECUTE") {
        return Effects {
            opaque: true,
            ..Effects::default()
        };
    }
    if word(first, "OPEN") {
        let mut terms = values(located, false);
        terms.opaque |= !commands::matches(code);
        if let Some(at) = commands::open_query_start(code) {
            terms.query = parsed_located_statement(&located[at..]);
            terms.opaque |= terms.query.is_none() || word(code[at], "EXECUTE");
        }
        return terms;
    }
    if word(first, "NULL") || word(first, "RETURN") {
        return Effects {
            opaque: code.len() != 1,
            ..Effects::default()
        };
    }
    if word(first, "EXIT") || word(first, "CONTINUE") {
        let when = boundary(code, "WHEN");
        let mut terms =
            when.map_or_else(Effects::default, |at| expressions(&located[at + 1..], true));
        terms.opaque |= when.unwrap_or(code.len()) > 2;
        return terms;
    }
    if let Some(valid) = keywords::keyword_statement(&[], first, code, true) {
        let mut terms = values(located, false);
        terms.opaque |= !valid;
        return terms;
    }
    if word(first, "SET") && super::super::sql::matches(code) {
        return Effects::default();
    }
    if commands::matches(code) {
        return targets::command_effects(code, located);
    }
    query(
        parsed_located_statement(located)
            .filter(|statement| matches!(statement, Statement::Query(_))),
    )
}

fn query(query: Option<Statement>) -> Effects {
    Effects {
        opaque: query.is_none(),
        query,
        ..Effects::default()
    }
}

fn values(located: &[&TokenWithSpan], declarations: bool) -> Effects {
    let tokens: Vec<_> = located.iter().map(|token| (*token).clone()).collect();
    let mut state = BodyState {
        declarations,
        ..BodyState::default()
    };
    let (expressions, parsed) = lock_values::projected_values_checked(&tokens, &mut state);
    Effects {
        expressions,
        project: true,
        opaque: !parsed,
        ..Effects::default()
    }
}

fn expressions(located: &[&TokenWithSpan], project: bool) -> Effects {
    let mut terms = Effects {
        project,
        ..Effects::default()
    };
    terms.add(located);
    terms
}
