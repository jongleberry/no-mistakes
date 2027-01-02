use super::super::super::transaction_flow::Snapshot as TransactionSnapshot;
use super::super::conditions;
use super::{abrupt, paths, select, truthiness, ScopeVisitor};
use oxc_ast::ast::{Expression, IfStatement, Statement};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

pub(in crate::embedded::walk) fn if_statement<'a>(
    visitor: &mut ScopeVisitor<'a>,
    statement: &IfStatement<'a>,
) {
    if visitor.executor_options.track_transaction_helpers {
        visit_if::<true>(visitor, statement);
    } else {
        visit_if::<false>(visitor, statement);
    }
}

fn visit_if<'a, const TRACK: bool>(visitor: &mut ScopeVisitor<'a>, statement: &IfStatement<'a>) {
    let (id, truth_arm) = conditions::choice_id(visitor, &statement.test, statement.span.start);
    visitor.note_output_guard(statement, id);
    let taken = conditions::truth_at(visitor, &statement.test);
    visitor.visit_variant_guard(&statement.test);
    let original = visitor.variant_snapshot();
    let paths = visitor.variant_paths.clone();
    let finite_paths = truthiness::finite_branches(visitor, &statement.test, &paths, id, truth_arm);
    let correlated = finite_paths.is_some();
    let (yes, no) = finite_paths
        .unwrap_or_else(|| truthiness::branches(visitor, &statement.test, &paths, id, truth_arm));
    let taken = paths::taken(&yes, &no).or(taken);
    let correlated = (correlated && taken.is_none()).then(|| (yes.clone(), no.clone()));
    let transaction_before = TRACK.then(|| TransactionSnapshot::capture(visitor));
    let exclusive = statement.alternate.as_ref().map(|_| statement.span.start);
    let tainted_test = visitor.expr_references_domain(&statement.test);
    let yes_guard = visitor.domain_guard(&statement.test, true);
    let no_guard = yes_guard.clone().map(|mut guard| {
        guard.include = !guard.include;
        guard
    });
    visitor.restore_reachable(&original, &yes);
    visitor.variant_paths = yes;
    let outer_write = visitor.optional_write;
    visitor.optional_write = optional_write(statement, taken);
    let choice_yes = visitor.push_choice_truthy_guard(&statement.test, true);
    visitor.push_domain_guard(&yes_guard);
    visitor.with_domain_condition(tainted_test, |visitor| {
        visit_arm::<TRACK>(
            visitor,
            &statement.consequent,
            exclusive.map(|id| (id, true)),
        );
    });
    visitor.pop_domain_guard(&yes_guard);
    visitor.pop_choice_truthy_guards(choice_yes);
    visitor.optional_write = outer_write;
    let left = visitor.variant_snapshot();
    let transaction_left = transaction_before.as_ref().map(|before| {
        let left = TransactionSnapshot::capture(visitor);
        before.restore(visitor);
        left
    });
    visitor.restore_reachable(&original, &no);
    visitor.variant_paths = no;
    if let Some(alternate) = &statement.alternate {
        let choice_no = visitor.push_choice_truthy_guard(&statement.test, false);
        visitor.push_domain_guard(&no_guard);
        visitor.with_domain_condition(tainted_test, |visitor| {
            visit_arm::<TRACK>(visitor, alternate, exclusive.map(|id| (id, false)));
        });
        visitor.pop_domain_guard(&no_guard);
        visitor.pop_choice_truthy_guards(choice_no);
    }
    let right = visitor.variant_snapshot();
    let (left, right) = if let Some((yes, no)) = correlated {
        let correlated_left = paths::changed_paths(visitor, &left, &right, &yes);
        let correlated_right = paths::changed_paths(visitor, &right, &left, &no);
        (correlated_left, correlated_right)
    } else {
        (left, right)
    };
    if let (Some(transaction_before), Some(transaction_left)) =
        (transaction_before, transaction_left)
    {
        let transaction_right = TransactionSnapshot::capture(visitor);
        let exits = super::super::super::transaction_flow::exits;
        match taken {
            Some(true) => transaction_left.restore(visitor),
            Some(false) => transaction_right.restore(visitor),
            None if exits(&statement.consequent) => {
                transaction_before.resume_after(&transaction_left, &transaction_right, visitor);
            }
            None if statement.alternate.as_ref().is_some_and(exits) => {
                transaction_before.resume_after(&transaction_right, &transaction_left, visitor);
            }
            None => transaction_left.join(&transaction_right, visitor),
        }
    }
    visitor.variant_paths = paths;
    let given = taken.is_none().then(|| {
        let arm_exits = |arm: &_, after: &crate::embedded::walk::variants::GivenTexts| {
            let exits = abrupt::given_exits(arm, visitor.break_ends_loop);
            visitor.arm_exits(&original.given, after, exits, |end| {
                abrupt::statement_throws_after(arm, end)
            })
        };
        (
            arm_exits(&statement.consequent, &left.given),
            statement
                .alternate
                .as_ref()
                .and_then(|arm| arm_exits(arm, &right.given)),
        )
    });
    let arms = (truth_arm, 1 - truth_arm);
    match taken {
        Some(true) => select(visitor, &left, &right),
        Some(false) => select(visitor, &right, &left),
        None if abrupt::throws(&statement.consequent) => select(visitor, &right, &left),
        None if statement
            .alternate
            .as_ref()
            .is_some_and(|arm| abrupt::throws(arm)) =>
        {
            select(visitor, &left, &right);
        }
        None if abrupt::leaves(&statement.consequent) => {
            abrupt::resume(visitor, (&left, &right), false, id, arms);
        }
        None if statement.alternate.as_ref().is_some_and(abrupt::leaves) => {
            abrupt::resume(visitor, (&left, &right), true, id, arms);
        }
        None => visitor.join_variants(&left, &right, id, arms),
    }
    if let Some(leaves) = given {
        visitor.join_given(&left.given, &right.given, leaves);
    }
}

fn visit_arm<'a, const TRACK: bool>(
    visitor: &mut ScopeVisitor<'a>,
    statement: &oxc_ast::ast::Statement<'a>,
    branch: Option<(u32, bool)>,
) {
    if TRACK {
        visitor.transaction_options.if_depth += 1;
    }
    if let Some((id, arm)) = branch {
        let function = visitor.member_query_proof.function_ids.last().copied();
        visitor
            .call_fragment_state
            .param_append_branches
            .push((function, id, arm));
    }
    visitor.with_control_flow(|visitor| visitor.visit_statement(statement));
    if branch.is_some() {
        visitor.call_fragment_state.param_append_branches.pop();
    }
    if TRACK {
        visitor.transaction_options.if_depth -= 1;
    }
}

/// Holder records are shared across arms. Only a lone optional assignment
/// has exactly the incoming and replacement values at the join. A second
/// write or an alternate can kill either value before the next read.
fn optional_write(statement: &IfStatement<'_>, taken: Option<bool>) -> Option<Span> {
    if statement.alternate.is_some() || taken.is_some() {
        return None;
    }
    let arm = match &statement.consequent {
        Statement::BlockStatement(block) if block.body.len() == 1 => &block.body[0],
        arm => arm,
    };
    let Statement::ExpressionStatement(expr) = arm else {
        return None;
    };
    let Expression::AssignmentExpression(write) = &expr.expression else {
        return None;
    };
    Some(write.right.span())
}
