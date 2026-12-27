use super::QueueVisitor;
use crate::extract_helpers::literal_expr;
use crate::extract_processor::note_job;
use oxc_ast::ast::{Expression, IfStatement, Statement, SwitchStatement};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::operator::BinaryOperator;

// An escape in a literal arm says nothing about any other name. Keep the
// restriction within this statement list and function, even for closures.
pub(super) fn statements<'a>(visitor: &mut QueueVisitor<'a>, statements: &[Statement<'a>]) {
    let outer = visitor.workers.literal_depth;
    for statement in statements {
        if let Statement::IfStatement(branch) = statement {
            if visit_branch(visitor, branch) {
                visitor.workers.literal_depth = Some(visitor.function_stack.len());
            }
        } else {
            visitor.visit_statement(statement);
        }
    }
    visitor.workers.literal_depth = outer;
}

fn condition(visitor: &QueueVisitor<'_>, branch: &IfStatement<'_>) -> Option<(String, bool)> {
    let Expression::BinaryExpression(test) = branch.test.get_inner_expression() else {
        return None;
    };
    let positive = match test.operator {
        BinaryOperator::Equality | BinaryOperator::StrictEquality => true,
        BinaryOperator::Inequality | BinaryOperator::StrictInequality => false,
        _ => return None,
    };
    for (name, value) in [(&test.left, &test.right), (&test.right, &test.left)] {
        if visitor.tracks_job_name(name) {
            return Some((literal_expr(value, &visitor.const_strings)?, positive));
        }
    }
    None
}

/// Returns whether only the literal name reaches the next statement.
pub(super) fn visit_branch<'a>(visitor: &mut QueueVisitor<'a>, branch: &IfStatement<'a>) -> bool {
    let Some((job, positive)) = condition(visitor, branch) else {
        walk::walk_if_statement(visitor, branch);
        return false;
    };
    let guard = !positive && crate::single_flight::terminates(&branch.consequent);
    if !positive && !guard && branch.alternate.is_none() {
        walk::walk_if_statement(visitor, branch);
        return false;
    }
    note_job(visitor, job);
    let outer = visitor.workers.literal_depth;
    let literal = Some(visitor.function_stack.len());
    if positive {
        visitor.workers.literal_depth = literal;
    }
    visitor.visit_statement(&branch.consequent);
    visitor.workers.literal_depth = outer;
    if let Some(other) = &branch.alternate {
        if !positive {
            visitor.workers.literal_depth = literal;
        }
        visitor.visit_statement(other);
        visitor.workers.literal_depth = outer;
    }
    guard
        || (positive
            && branch
                .alternate
                .as_ref()
                .is_some_and(crate::single_flight::terminates))
}

pub(crate) fn visit_switch<'a>(visitor: &mut QueueVisitor<'a>, stmt: &SwitchStatement<'a>) {
    let tracks = visitor.tracks_job_name(&stmt.discriminant);
    crate::extract_processor::note_switch(visitor, stmt);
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
    for case in &stmt.cases {
        visitor.facts.const_numbers.clone_from(&case_numbers);
        let label = tracks
            .then(|| {
                case.test.as_ref().and_then(|test| {
                    crate::extract_helpers::literal_expr(test, &visitor.const_strings)
                })
            })
            .flatten();
        open |= label.is_none();
        let previous = visitor.current_case.clone();
        if label.is_some() {
            reaching.extend(label.iter().cloned());
            visitor.current_case = label;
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
            visitor.visit_statement(statement);
            if tracks && crate::single_flight::terminates(statement) {
                visitor.sweep_labels.clear();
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
