use super::{iteration, scan::finding, CompiledOptions, NOOP_UPSERT, SELF_ASSIGNMENT_UPDATE};
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::postgres::{
    SqlConflictArbiter, SqlOnConflictAction, SqlOnConflictFact, SqlStatementFileFacts, SqlValueForm,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn located_findings(
    file: &str,
    facts: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    line_at: impl Fn(usize) -> usize,
) -> Vec<(SqlFactSite, RuleFinding)> {
    let mut findings =
        iteration::located_findings(file, facts, &opts.shapes, &opts.iteration, &line_at);
    if opts.shapes.noop_upsert {
        findings.extend(facts.inserts.iter().enumerate().filter_map(|(index, insert)| {
            if !insert.executed || !insert.on_conflict.as_ref().is_some_and(is_noop_upsert) {
                return None;
            }
            Some((
                SqlFactSite::Insert(index),
                finding(
                    file,
                    line_at(insert.line),
                    "ON CONFLICT only copies conflict-key columns from EXCLUDED, which can write a new row version on a hit. If you only need the existing row, read it first and insert on a miss.",
                    NOOP_UPSERT,
                ),
            ))
        }));
    }
    if opts.shapes.self_assignment_update {
        findings.extend(
            facts
                .writes
                .iter()
                .enumerate()
                .filter(|(_, write)| write.self_assignment_only)
                .map(|(index, write)| {
                    (
                        SqlFactSite::Write(index),
                        finding(
                            file,
                            line_at(write.line),
                            "UPDATE sets every assigned column to itself and still writes a row version. Set the column you mean to change.",
                            SELF_ASSIGNMENT_UPDATE,
                        ),
                    )
                }),
        );
    }
    findings
}

fn is_noop_upsert(conflict: &SqlOnConflictFact) -> bool {
    let SqlConflictArbiter::Columns(columns) = &conflict.arbiter else {
        return false;
    };
    conflict.action == SqlOnConflictAction::DoUpdate
        && !conflict.assignments.is_empty()
        && conflict.assignments.iter().all(|assignment| {
            columns.contains(&assignment.column)
                && matches!(&assignment.form, SqlValueForm::Excluded { column } if column == &assignment.column)
        })
}
