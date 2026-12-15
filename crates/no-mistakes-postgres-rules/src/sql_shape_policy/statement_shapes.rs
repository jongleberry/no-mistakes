use super::{
    finding, iteration, query_expressions, Evaluator, NOOP_UPSERT, SELF_ASSIGNMENT_UPDATE,
};
use no_mistakes_postgres_engine::{
    SchemaCatalog, SqlConflictArbiter, SqlOnConflictFact, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::statement_facts::SqlFactSite;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn located_findings(
    file: &str,
    facts: &SqlStatementFileFacts,
    opts: &Evaluator<'_>,
    catalog: Option<&SchemaCatalog>,
    line_at: impl Fn(usize) -> usize,
) -> Vec<(SqlFactSite, RuleFinding)> {
    let shapes = opts.shapes;
    let mut findings =
        iteration::located_findings(file, facts, shapes, opts.iteration, opts.usage, &line_at);
    findings.extend(query_expressions::located_findings(
        file, facts, shapes, catalog, &line_at,
    ));
    if shapes.noop_upsert {
        findings.extend(facts.inserts.iter().enumerate().filter_map(|(index, insert)| {
            if !insert.executed || !insert.on_conflict.as_ref().is_some_and(is_noop_upsert) {
                return None;
            }
            Some((
                SqlFactSite::Insert(index),
                finding(
                    file,
                    line_at(insert.line),
                    "ON CONFLICT only copies conflict-key columns from EXCLUDED, which can write a new row version on a hit. Keep the update if it must preserve the incoming spelling or representation. If you only need the existing row, read it first and insert on a miss.",
                    NOOP_UPSERT,
                ),
            ))
        }));
    }
    if shapes.self_assignment_update {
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
    matches!(conflict.arbiter, SqlConflictArbiter::Columns(_)) && conflict.copies_conflict_keys_only
}
