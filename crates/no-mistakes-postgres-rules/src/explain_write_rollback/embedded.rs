//! Evaluate embedded JS/TS executor calls for unrolled-back EXPLAIN ANALYZE writes.
use super::embedded_helpers::{rollback_decision, RollbackDecision};
use super::RULE_ID;
use crate::held_client::options::CompiledTransactionFactory;
use crate::lock_reason::is_unresolved_call;
use crate::unread::text_may;
use no_mistakes_postgres_engine::explain_write_rollback::embedded::{
    analyze_sql, unread_may_explain, EmbeddedSqlExplainOutcome,
};
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts, SqlResidualReason};
use no_mistakes_postgres_sql::statement_start::explain_may_execute;
use no_mistakes_rule_kernel::finding::RuleFinding;

struct EmitSink<'a> {
    file: &'a str,
    line: usize,
    decision: RollbackDecision,
    reported_kinds: Vec<&'static str>,
    reported_unanalyzable: bool,
    record_gap: &'a mut dyn FnMut(&RuleFinding, SqlResidualReason),
    findings: &'a mut Vec<RuleFinding>,
    unanalyzable: &'a mut Vec<RuleFinding>,
}

impl EmitSink<'_> {
    fn emit(&mut self, outcome: EmbeddedSqlExplainOutcome) {
        match outcome {
            EmbeddedSqlExplainOutcome::Safe => {}
            EmbeddedSqlExplainOutcome::Write { kind } => {
                if self.decision == RollbackDecision::RolledBack {
                    return;
                }
                if self.reported_kinds.contains(&kind) {
                    return;
                }
                self.reported_kinds.push(kind);
                let outcome_text = if self.decision == RollbackDecision::Committed {
                    "inside a transaction that commits"
                } else if self.decision == RollbackDecision::UnrolledBackInTx {
                    "without a guaranteed ROLLBACK on every path"
                } else {
                    "with autocommit enabled"
                };
                self.findings.push(RuleFinding {
                    rule: RULE_ID.to_owned(),
                    file: self.file.to_owned(),
                    line: self.line,
                    message: format!(
                        "{}:{}: EXPLAIN ANALYZE executes {kind} {outcome_text}. Run this write plan inside a transaction that rolls back on every path (e.g. try/finally or a configured rollbackHelpers helper), or remove ANALYZE to inspect the plan without executing the write.",
                        self.file, self.line
                    ),
                    import: None,
                    target: Some(kind.to_owned()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                });
            }
            EmbeddedSqlExplainOutcome::Unanalyzable(reason) => {
                if !self.reported_unanalyzable {
                    self.reported_unanalyzable = true;
                    let finding = unanalyzable_finding(self.file, self.line, reason);
                    match reason {
                        "SQL query could not be parsed completely" => {
                            (self.record_gap)(&finding, SqlResidualReason::InvalidSql);
                        }
                        "EXPLAIN SQL text could not be statically resolved" => {
                            (self.record_gap)(&finding, SqlResidualReason::OpaqueSqlTail);
                        }
                        _ => {} // Uncertain EXPLAIN options are a separate question.
                    }
                    self.unanalyzable.push(finding);
                }
            }
        }
    }
}

pub fn evaluate_embedded(
    file: &str,
    embedded: &EmbeddedSqlFileFacts,
    helper_matches: &dyn Fn((u32, u32), usize) -> bool,
    factory_at: &dyn Fn((u32, u32)) -> Option<CompiledTransactionFactory>,
    findings: &mut Vec<RuleFinding>,
    unanalyzable: &mut Vec<RuleFinding>,
    mut record_gap: impl FnMut((u32, u32), &RuleFinding, SqlResidualReason),
) {
    for (call, &span) in embedded.calls.iter().zip(&embedded.call_spans) {
        let ctx = embedded
            .explain_write_rollback
            .binary_search_by_key(&span, |item| item.call_span)
            .ok()
            .map(|idx| &embedded.explain_write_rollback[idx]);
        let factory = ctx
            .and_then(|ctx| ctx.factory_handle.as_ref())
            .and_then(|handle| factory_at(handle.factory_span));
        let decision = rollback_decision(ctx, helper_matches, factory.as_ref());
        let line = call.line.max(1) as usize;

        let mut sink = EmitSink {
            file,
            line,
            decision,
            reported_kinds: Vec::new(),
            reported_unanalyzable: false,
            record_gap: &mut |finding, reason| record_gap(span, finding, reason),
            findings,
            unanalyzable,
        };
        if call.variants.is_empty() {
            if let Some(sql) = call.sql_text.as_deref() {
                let outcome = analyze_sql(sql);
                // Interpolated values can mark a single plan dynamic even when
                // its write is known. There is no alternative left to check.
                let write = matches!(outcome, EmbeddedSqlExplainOutcome::Write { .. });
                sink.emit(outcome);
                if write {
                    continue;
                }
            }
        } else {
            for variant in &call.variants {
                sink.emit(analyze_sql(&variant.sql_text));
            }
        }

        // A rolled-back write produces no finding and cannot cover an unread arm.
        let unread = is_unresolved_call(call) || call.is_unanalyzable();
        if !unread || !sink.reported_kinds.is_empty() {
            continue;
        }
        let prefix = ctx.and_then(|c| c.dynamic_prefix.as_deref());
        if sink.reported_unanalyzable {
            continue;
        }
        if let Some(reason) = unread_reason(call, prefix, embedded, span) {
            let finding = unanalyzable_finding(file, line, reason);
            (sink.record_gap)(&finding, SqlResidualReason::OpaqueSqlTail);
            sink.unanalyzable.push(finding);
        }
    }
}

/// Why a query that was not read may be an `EXPLAIN`, or `None` when its known
/// start is another statement.
fn unread_reason(
    call: &EmbeddedSqlCall,
    prefix: Option<&str>,
    embedded: &EmbeddedSqlFileFacts,
    span: (u32, u32),
) -> Option<&'static str> {
    // An `EXPLAIN` also counts when it was appended to what is already known.
    let arms = (embedded.object_queries.get(&span).into_iter()).flat_map(|query| &query.arms);
    let read = arms.clone().map(|arm| &arm.call).chain([call]);
    let fragments = (embedded.call_fragments.get(&span).into_iter().flatten())
        .chain(arms.flat_map(|arm| &arm.fragments));
    let mut texts = (prefix.filter(|_| call.sql_text.is_none()).into_iter())
        .chain(read.flat_map(|call| {
            let variants = call.variants.iter().map(|variant| &variant.sql_text);
            call.sql_text.iter().chain(variants).map(String::as_str)
        }))
        .chain(
            fragments.flat_map(|f| f.context_sql.as_deref().into_iter().chain([f.sql.as_str()])),
        );
    if texts.any(explain_may_execute) {
        return Some("EXPLAIN SQL text could not be statically resolved");
    }
    text_may(call, prefix, embedded, span, unread_may_explain)
        .then_some("executor SQL could not be resolved")
}

fn unanalyzable_finding(file: &str, line: usize, reason: &str) -> RuleFinding {
    let fix = match reason {
        "executor SQL could not be resolved" => "Pass each complete statement directly to the executor as a literal or trusted SQL template. Bind runtime values separately.",
        "EXPLAIN SQL text could not be statically resolved" => "Write the EXPLAIN options and the whole planned statement together as literal SQL. Bind runtime values separately.",
        _ => "Rewrite the query so its SQL can be statically analyzed, suppress with `// no-mistakes-disable-next-line postgres-explain-write-rollback: reason`, or set options.unanalyzable to advise or ignore.",
    };
    RuleFinding {
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: format!("{file}:{line}: cannot verify {RULE_ID} ({reason}). {fix}"),
        import: None,
        target: Some("unanalyzable".to_owned()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
