use super::CompiledOptions;
mod recovered;
use crate::postgres::{
    sql_identifier_syntax::{
        helper_recovery::ApplicationKey, literal_projection::ProjectedLiteral, Input, SqlCall,
        TransformedLiteral,
    },
    SqlVerdictStatus,
};
use crate::postgres_no_transformed_uuid_predicates::evaluate::{
    Columns, UNOBSERVED_EXPRESSION_INDEX,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::{collections::BTreeMap, path::Path};

type Literals = BTreeMap<(Option<ApplicationKey>, (u32, u32)), TransformedLiteral>;

pub(super) use super::super::evaluate::low::{mark_reason, Outcome};

pub(super) struct EvaluationContext<'a> {
    pub facts: &'a dyn no_mistakes_core::codebase::check_facts::SqlFactContext,
    pub root: &'a Path,
    pub caller: &'a Path,
    pub relative: &'a str,
    pub application: &'a ApplicationKey,
    pub call: &'a SqlCall,
    pub literals: &'a Literals,
    pub columns: &'a Columns<'a>,
    pub options: &'a CompiledOptions,
    pub suppressed: bool,
}

pub(super) fn evaluate(
    context: &EvaluationContext<'_>,
    groups: &mut super::super::groups::Groups,
) -> (Outcome, Vec<RuleFinding>) {
    let call = context.call;
    let mut outcome = Outcome::default();
    let mut findings = Vec::new();
    match &call.input {
        Input::Sql { source_span, .. } => {
            direct(context, *source_span, &mut outcome, &mut findings, groups);
        }
        Input::Recovered(proof) => {
            recovered::recovered(context, proof, &mut outcome, &mut findings, groups);
        }
        _ => {
            outcome.mark_input_unknown();
            add_unknown(context, &mut findings);
        }
    }
    (outcome, findings)
}

fn direct(
    context: &EvaluationContext<'_>,
    source_span: (u32, u32),
    outcome: &mut Outcome,
    findings: &mut Vec<RuleFinding>,
    groups: &mut super::super::groups::Groups,
) {
    let EvaluationContext {
        relative,
        literals,
        columns,
        options,
        suppressed,
        call,
        ..
    } = context;
    let call_line = call.line as usize;
    match literals.get(&(None, source_span)) {
        Some(ProjectedLiteral::Direct(Ok(Some(uses)))) => {
            for use_ in uses {
                match columns.resolve(use_) {
                    Ok((table, true)) => {
                        outcome.status = SqlVerdictStatus::Violation;
                        let mut finding = super::super::scan::finding(relative, table, use_);
                        if *suppressed {
                            finding.line = call_line;
                        }
                        groups.push(
                            (
                                relative.to_string(),
                                None,
                                use_.expression_site,
                                Some((relative.to_string(), false, source_span.0 as usize)),
                                Vec::new(),
                            ),
                            finding.into(),
                        );
                    }
                    Err(reason) => {
                        mark_reason(outcome, reason.code());
                        if options.fail_unanalyzable && reason.code() != UNOBSERVED_EXPRESSION_INDEX
                        {
                            let line = if *suppressed { call_line } else { use_.line };
                            findings.push(super::super::scan::unknown_for_reason(
                                relative,
                                line,
                                reason.code(),
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        // The whole literal was read and does not parse.
        Some(ProjectedLiteral::Direct(Err(()))) => {
            mark_reason(
                outcome,
                no_mistakes_postgres_engine::SqlResidualReason::InvalidSql.code(),
            );
            if options.fail_unanalyzable {
                findings.push(crate::query_gap::record(
                    context.facts,
                    call.span,
                    no_mistakes_postgres_engine::SqlResidualReason::InvalidSql,
                    super::super::scan::unparsed(relative, call_line),
                ));
            }
        }
        Some(ProjectedLiteral::Direct(Ok(None))) | None => {
            mark_reason(
                outcome,
                "SQL is unanalyzable at effort low; pass a literal string or interpolation-free template directly to the imported executor or through one local const, or use effort max",
            );
            add_unknown(context, findings);
        }
        _ => {
            outcome.mark_input_unknown();
            add_unknown(context, findings);
        }
    }
}

fn add_unknown(context: &EvaluationContext<'_>, findings: &mut Vec<RuleFinding>) {
    if context.options.fail_unanalyzable {
        findings.push(crate::query_gap::record(
            context.facts,
            context.call.span,
            no_mistakes_postgres_engine::SqlResidualReason::OpaqueSqlTail,
            super::super::scan::unknown(context.relative, context.call.line as usize),
        ));
    }
}

fn add_unknown_for_reason(
    relative: &str,
    line: usize,
    reason: &str,
    options: &CompiledOptions,
    findings: &mut Vec<RuleFinding>,
) {
    if options.fail_unanalyzable {
        findings.push(super::super::scan::unknown_for_reason(
            relative, line, reason,
        ));
    }
}
