use super::super::cache;
use super::{
    add_unknown, add_unknown_for_reason, mark_reason, EvaluationContext, Outcome,
    UNOBSERVED_EXPRESSION_INDEX,
};
use crate::postgres::{
    sql_identifier_syntax::{helper_recovery::Recovered, literal_projection::ProjectedLiteral},
    RecoveredSql, SqlVerdictStatus,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn recovered(
    context: &EvaluationContext<'_>,
    proof: &Recovered,
    outcome: &mut Outcome,
    findings: &mut Vec<RuleFinding>,
    groups: &mut super::super::super::groups::Groups,
) {
    let EvaluationContext {
        application,
        call,
        literals,
        relative,
        options,
        ..
    } = context;
    let mut parse_failed = false;
    let key = (Some((*application).clone()), call.span);
    let missing_projection =
        if let Some(ProjectedLiteral::Recovered { alternatives }) = literals.get(&key) {
            project_alternatives(
                context,
                alternatives,
                outcome,
                findings,
                &mut parse_failed,
                groups,
            );
            false
        } else {
            true
        };
    let invalid = parse_failed || missing_projection;
    if !proof.complete() || invalid {
        outcome.uncertain = true;
        outcome.mark_uncertain(invalid);
    }
    if !proof.complete() || missing_projection {
        add_unknown(context, findings);
    } else if parse_failed && options.fail_unanalyzable {
        findings.push(crate::query_gap::record(
            context.facts,
            call.span,
            no_mistakes_postgres_engine::SqlResidualReason::InvalidSql,
            super::super::super::scan::unparsed(relative, call.line as usize),
        ));
    }
}

fn project_alternatives(
    context: &EvaluationContext<'_>,
    alternatives: &[(
        RecoveredSql,
        Result<Vec<crate::postgres::statements::SqlTransformedColumnUseFact>, ()>,
    )],
    outcome: &mut Outcome,
    findings: &mut Vec<RuleFinding>,
    invalid: &mut bool,
    groups: &mut super::super::super::groups::Groups,
) {
    let EvaluationContext {
        root,
        caller,
        relative,
        call,
        columns,
        options,
        suppressed,
        ..
    } = context;
    for (sql, facts) in alternatives {
        groups.begin_projection();
        match facts {
            Ok(uses) => {
                for use_ in uses {
                    match columns.resolve(use_) {
                        Ok((table, true)) => {
                            outcome.status = SqlVerdictStatus::Violation;
                            let mut finding =
                                cache::recovered_finding(root, caller, sql, use_, table);
                            if *suppressed {
                                finding.file = relative.to_string();
                                finding.line = call.line as usize;
                            }
                            groups.push(
                                cache::recovered_site(root, caller, sql, use_, call.span.0),
                                finding.into(),
                            );
                        }
                        Err(reason) => {
                            mark_reason(outcome, reason.code());
                            if reason.code() != UNOBSERVED_EXPRESSION_INDEX {
                                add_unknown_for_reason(
                                    relative,
                                    call.line as usize,
                                    reason.code(),
                                    options,
                                    findings,
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
            Err(()) => {
                *invalid = true;
                outcome.uncertain = true;
            }
        }
    }
}
