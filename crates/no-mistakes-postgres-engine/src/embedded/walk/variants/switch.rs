use super::super::domain_guards::{statements_exit, string, DomainGuard};
use super::super::{resolve, ScopeVisitor};
use super::control::{abrupt, branch_paths, Snapshot};
use oxc_ast::ast::{Statement, SwitchStatement};
use oxc_ast_visit::Visit;
pub(in crate::embedded::walk) mod labels;
mod opaque;
mod state;
use state::join;

pub(in crate::embedded::walk) fn statement<'a>(
    visitor: &mut ScopeVisitor<'a>,
    statement: &SwitchStatement<'a>,
) {
    if visitor.executor_options.track_transaction_helpers {
        visitor.transaction_options.suspended += 1;
        visit_switch(visitor, statement);
        visitor.transaction_options.suspended -= 1;
    } else {
        visit_switch(visitor, statement);
    }
}

fn visit_switch<'a>(visitor: &mut ScopeVisitor<'a>, statement: &SwitchStatement<'a>) {
    let effectful = visitor.expression_mutates_builder(&statement.discriminant)
        || statement.cases.iter().any(|case| {
            case.test.as_ref().is_some_and(|test| {
                visitor.expression_mutates_builder(test) || labels::contains_write(test)
            })
        });
    visitor.visit_expression(&statement.discriminant);
    visitor.push_scope();
    for case in &statement.cases {
        resolve::record_statements(&case.consequent, visitor);
    }
    let tainted_switch = visitor.expr_references_domain(&statement.discriminant)
        || statement.cases.iter().any(|case| {
            case.test
                .as_ref()
                .is_some_and(|t| visitor.expr_references_domain(t))
        });
    if effectful {
        // Failed labels execute cumulatively before the selected label. Their
        // SQL and scalar mutations cannot use independent branch-entry facts.
        visitor.forget_effectful_sql_prefixes(&statement.discriminant);
        for case in &statement.cases {
            if let Some(test) = &case.test {
                visitor.forget_effectful_sql_prefixes(test);
            }
        }
        visitor.invalidate_execution_variants();
        visitor.with_domain_condition(tainted_switch, |visitor| {
            opaque::visit_cases(visitor, statement);
        });
        visitor.pop_scope();
        visitor.invalidate_execution_variants();
        return;
    }
    let break_ends_loop = std::mem::take(&mut visitor.break_ends_loop);
    let entry = visitor.variant_snapshot();
    let paths = visitor.variant_paths.clone();
    let discriminant = visitor.domain_target(&statement.discriminant);
    let mut fallthrough: Option<Snapshot> = None;
    let mut fallthrough_paths = Vec::new();
    let mut exits: Option<Snapshot> = None;
    let mut exits_paths = Vec::new();
    for (index, case) in statement.cases.iter().enumerate() {
        visitor.restore_variants(&entry);
        let direct = branch_paths(&paths, u64::from(statement.span.start), index as u32);
        visitor.variant_paths = direct.clone();
        // A failed earlier label reaches this test from the entry state;
        // falling through an earlier body skips the test entirely.
        if let Some(test) = &case.test {
            visitor.visit_expression(test);
        }
        let direct_given = visitor.given_texts();
        let direct_state = visitor.variant_snapshot();
        if let Some(prior) = &fallthrough {
            join(
                visitor,
                Some(prior),
                &fallthrough_paths,
                &direct_state,
                &direct,
                u64::from(statement.span.start),
            );
        }
        visitor.variant_paths.extend(fallthrough_paths.clone());
        let terminal_break = matches!(case.consequent.last(), Some(Statement::BreakStatement(break_)) if break_.label.is_none());
        let length = case.consequent.len() - usize::from(terminal_break);
        let guards = case_guards(discriminant.as_ref(), statement, index, &case.test);
        visitor.walk_with_guards(&guards, |visitor| {
            visitor.with_domain_condition(tainted_switch, |visitor| {
                visitor.with_control_flow(|visitor| {
                    visitor.walk_guarded_statements(&case.consequent[..length]);
                });
            });
        });
        let current = visitor.variant_snapshot();
        let current_paths = visitor.variant_paths.clone();
        if terminal_break {
            exits = Some(join(
                visitor,
                exits.as_ref(),
                &exits_paths,
                &current,
                &current_paths,
                u64::from(statement.span.start),
            ));
            exits_paths.extend(current_paths);
            fallthrough = None;
            fallthrough_paths.clear();
        } else {
            let mut current = current;
            let last_exits = case
                .consequent
                .last()
                .and_then(|last| abrupt::given_exits(last, false));
            if let Some(exits) = visitor.arm_exits(&direct_given, &current.given, last_exits, |e| {
                abrupt::statements_throws_after(&case.consequent[..length], e)
            }) {
                visitor.join_given(&current.given, &direct_given, (Some(exits), None));
                current.given = visitor.given_texts();
            }
            fallthrough = Some(current);
            fallthrough_paths = visitor.variant_paths.clone();
        }
    }
    if let Some(prior) = &fallthrough {
        exits = Some(join(
            visitor,
            exits.as_ref(),
            &exits_paths,
            prior,
            &fallthrough_paths,
            u64::from(statement.span.start),
        ));
        exits_paths.extend(fallthrough_paths);
    }
    if !statement.cases.iter().any(|case| case.test.is_none()) {
        visitor.restore_variants(&entry);
        visitor.variant_paths = branch_paths(
            &paths,
            u64::from(statement.span.start),
            statement.cases.len() as u32,
        );
        let absent = visitor.variant_snapshot();
        let absent_paths = visitor.variant_paths.clone();
        exits = Some(join(
            visitor,
            exits.as_ref(),
            &exits_paths,
            &absent,
            &absent_paths,
            u64::from(statement.span.start),
        ));
    }
    visitor.restore_variants(exits.as_ref().unwrap_or(&entry));
    state::select(visitor, statement);
    visitor.variant_paths = paths;
    visitor.break_ends_loop = break_ends_loop;
    visitor.pop_scope();
}

/// Labels that reach a case body only by matching it narrow the discriminant
/// to the label literal; `default` excludes every literal the switch names.
/// A body control can fall into from above proves nothing.
fn case_guards(
    discriminant: Option<&(u32, String)>,
    statement: &SwitchStatement<'_>,
    index: usize,
    test: &Option<oxc_ast::ast::Expression<'_>>,
) -> Vec<DomainGuard> {
    let Some((domain, key)) = discriminant else {
        return Vec::new();
    };
    if index > 0 && !statements_exit(&statement.cases[index - 1].consequent) {
        return Vec::new();
    }
    let guard = |literal, include| DomainGuard {
        domain: *domain,
        key: key.clone(),
        literals: vec![literal],
        include,
        runtime_proof: false,
    };
    match test {
        Some(test) => string(test).map(|literal| vec![guard(literal, true)]),
        None => Some(
            statement
                .cases
                .iter()
                .filter_map(|case| case.test.as_ref())
                .filter_map(string)
                .map(|literal| guard(literal, false))
                .collect(),
        ),
    }
    .unwrap_or_default()
}
