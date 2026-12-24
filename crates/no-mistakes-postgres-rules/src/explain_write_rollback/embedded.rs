//! Evaluate embedded JS/TS executor calls for unrolled-back EXPLAIN ANALYZE writes.
use super::compile::RollbackHelperOption;
use super::embedded_helpers::{rollback_decision, RollbackDecision};
use super::RULE_ID;
use crate::held_client::options::CompiledTransactionFactory;
use no_mistakes_postgres_engine::explain_write_rollback::embedded::{
    analyze_sql, fragment_starts_statement, starts_with_explain, starts_with_statement,
    EmbeddedSqlExplainOutcome,
};
use no_mistakes_postgres_engine::EmbeddedSqlFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;

const UNREAD: &str =
    "executed SQL could not be statically resolved, so an EXPLAIN ANALYZE of a write cannot be ruled out";

struct EmitSink<'a> {
    file: &'a str,
    line: usize,
    decision: RollbackDecision,
    reported_kinds: Vec<&'static str>,
    reported_unanalyzable: bool,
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
                    push_unanalyzable(self.file, self.line, reason, self.unanalyzable);
                }
            }
        }
    }
}

/// `unread` gets the queries that may be a plan or anything else. They are only
/// ever advice, because most queries are not plans.
pub fn evaluate_embedded(
    file: &str,
    embedded: &EmbeddedSqlFileFacts,
    rollback_helpers: &[RollbackHelperOption],
    factory_at: &dyn Fn((u32, u32)) -> Option<CompiledTransactionFactory>,
    findings: &mut Vec<RuleFinding>,
    unanalyzable: &mut Vec<RuleFinding>,
    unread: &mut Vec<RuleFinding>,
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
        let decision = rollback_decision(file, ctx, rollback_helpers, factory.as_ref());
        let line = call.line.max(1) as usize;

        if !call.variants.is_empty() {
            let mut sink = EmitSink {
                file,
                line,
                decision,
                reported_kinds: Vec::new(),
                reported_unanalyzable: false,
                findings,
                unanalyzable,
            };
            for variant in &call.variants {
                sink.emit(analyze_sql(&variant.sql_text));
            }
            continue;
        }

        if let Some(sql) = call.sql_text.as_deref() {
            if call.is_unanalyzable() && !starts_with_statement(sql) {
                push_unanalyzable(file, line, UNREAD, unread);
                continue;
            }
            let mut sink = EmitSink {
                file,
                line,
                decision,
                reported_kinds: Vec::new(),
                reported_unanalyzable: false,
                findings,
                unanalyzable,
            };
            sink.emit(analyze_sql(sql));
            continue;
        }

        let fragments = embedded.call_fragments.get(&span).into_iter().flatten();
        let start = ctx.and_then(|ctx| ctx.dynamic_prefix.as_deref());
        let starts: Vec<&str> = fragments
            .clone()
            .filter_map(|fragment| fragment.context_sql.as_deref())
            .chain(start)
            .collect();
        let mut pieces = fragments.clone().map(|fragment| fragment.sql.as_str());
        // Text after a value that is not known says nothing about the start.
        let mut first_pieces = fragments
            .filter(|fragment| {
                fragment.context_sql.is_none() && fragment.preceding_tokens.is_none()
            })
            .map(|fragment| fragment.sql.as_str());
        if starts.iter().any(|text| starts_with_explain(text)) || pieces.any(starts_with_explain) {
            push_unanalyzable(
                file,
                line,
                "EXPLAIN SQL text could not be statically resolved",
                unanalyzable,
            );
        } else if !starts.iter().any(|text| starts_with_statement(text))
            && !first_pieces.any(fragment_starts_statement)
        {
            push_unanalyzable(file, line, UNREAD, unread);
        }
    }
}

fn push_unanalyzable(file: &str, line: usize, reason: &str, out: &mut Vec<RuleFinding>) {
    out.push(RuleFinding {
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line,
        message: format!(
            "{file}:{line}: cannot verify {RULE_ID} ({reason}). Rewrite the query so its SQL can be statically analyzed, suppress with `// no-mistakes-disable-next-line {RULE_ID}: reason`, or set options.unanalyzable to advise or ignore."
        ),
        import: None,
        target: Some("unanalyzable".to_owned()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    });
}
