use super::QueueVisitor;
use crate::dedup_case::DedupCase;
use crate::extract_processor::{note_case, note_condition};
use crate::single_flight::terminates;
use oxc_ast::ast::{Expression, IfStatement, Statement, SwitchStatement};
use oxc_ast_visit::{walk, Visit};

// An escape in a literal arm says nothing about any other name. Keep the
// restriction within this statement list and function, even for closures.
pub(super) fn statements<'a>(visitor: &mut QueueVisitor<'a>, statements: &[Statement<'a>]) {
    let outer = visitor.workers.literal_depth;
    let previous = visitor.current_case.clone();
    for statement in statements {
        if let Statement::IfStatement(branch) = statement {
            let (literal, restriction) = visit_branch(visitor, branch);
            if let Some(case) = restriction {
                visitor.current_case = Some(case);
            }
            if literal {
                visitor.workers.literal_depth = Some(visitor.function_stack.len());
            }
        } else {
            visitor.visit_statement(statement);
        }
    }
    visitor.current_case = previous;
    visitor.workers.literal_depth = outer;
}

/// Keep dispatch coverage separate from the path that reaches later siblings.
pub(super) fn visit_branch<'a>(
    visitor: &mut QueueVisitor<'a>,
    branch: &IfStatement<'a>,
) -> (bool, Option<DedupCase>) {
    let positive = match branch.test.get_inner_expression() {
        Expression::BinaryExpression(test) => note_condition(visitor, test),
        _ => None,
    };
    let condition = DedupCase::condition(visitor, &branch.test);
    if positive.is_none() {
        if condition.is_none() {
            walk::walk_if_statement(visitor, branch);
            return (false, None);
        }
        visitor.visit_expression(&branch.test);
    }
    let previous = visitor.current_case.clone();
    let outer = visitor.workers.literal_depth;
    let literal = Some(visitor.function_stack.len());
    if positive == Some(true) {
        visitor.workers.literal_depth = literal;
    }
    if let Some((case, matches)) = &condition {
        let index = usize::from(!matches);
        visitor.current_case = Some(case.arm(index..=index));
    }
    visitor.visit_statement(&branch.consequent);
    visitor.workers.literal_depth = outer;
    if let Some(other) = &branch.alternate {
        if positive == Some(false) {
            visitor.workers.literal_depth = literal;
        }
        if let Some((case, matches)) = &condition {
            let index = usize::from(*matches);
            visitor.current_case = Some(case.arm(index..=index));
        }
        visitor.visit_statement(other);
        visitor.workers.literal_depth = outer;
    }
    visitor.current_case = previous;
    let else_exits = branch.alternate.as_ref().is_some_and(terminates);
    let literal = positive == Some(false) || positive == Some(true) && else_exits;
    let restriction = condition.and_then(|(case, equality)| {
        let index = match (terminates(&branch.consequent), else_exits) {
            (false, false) => return None,
            (true, false) => usize::from(equality),
            (false, true) => usize::from(!equality),
            (true, true) => 2, // Neither the comparison nor its default arm survives.
        };
        Some(case.arm(index..=index))
    });
    (literal, restriction)
}

pub(crate) fn visit_switch<'a>(visitor: &mut QueueVisitor<'a>, stmt: &SwitchStatement<'a>) {
    let tracks = visitor.tracks_job_name(&stmt.discriminant);
    if !tracks {
        visitor.visit_expression(&stmt.discriminant);
    }
    let numbers = visitor.facts.const_numbers.clone();
    for case in &stmt.cases {
        crate::number_scope::hide_statements(visitor, &case.consequent);
    }
    let mut open = false;
    let mut reaching = Vec::new();
    let case_numbers = visitor.facts.const_numbers.clone();
    let mut switch = tracks.then(|| DedupCase::new(visitor, stmt));
    let mut first = 0;
    for (index, case) in stmt.cases.iter().enumerate() {
        visitor.facts.const_numbers.clone_from(&case_numbers);
        let label = tracks
            .then(|| {
                case.test.as_ref().and_then(|test| {
                    crate::extract_helpers::literal_expr(test, &visitor.const_strings)
                })
            })
            .flatten();
        open |= tracks
            && !case
                .test
                .as_ref()
                .is_some_and(|test| note_case(visitor, test));
        let previous = visitor.current_case.clone();
        reaching.extend(label);
        if let Some(switch) = &switch {
            visitor.current_case = Some(switch.arm(first..=index));
        }
        if let Some(test) = &case.test {
            visitor.visit_expression(test);
        }
        if tracks {
            std::mem::swap(&mut visitor.sweep_labels, &mut reaching);
        }
        crate::number_scope::prepare_statements(visitor, &case.consequent);
        let outer = visitor.workers.literal_depth;
        if tracks && !open {
            visitor.workers.literal_depth = Some(visitor.function_stack.len());
        }
        for statement in &case.consequent {
            if let Statement::IfStatement(branch) = statement {
                if let (_, Some(restriction)) = visit_branch(visitor, branch) {
                    if let Some(switch) = &mut switch {
                        switch.restrict_fallthrough(index, restriction.clone());
                    }
                    visitor.current_case = Some(restriction);
                }
            } else {
                visitor.visit_statement(statement);
            }
            if tracks && terminates(statement) {
                visitor.sweep_labels.clear();
                first = index + 1;
                open = false;
            }
        }
        if tracks {
            std::mem::swap(&mut visitor.sweep_labels, &mut reaching);
        }
        visitor.workers.literal_depth = outer;
        visitor.current_case = previous;
    }
    visitor.facts.const_numbers = numbers;
}
