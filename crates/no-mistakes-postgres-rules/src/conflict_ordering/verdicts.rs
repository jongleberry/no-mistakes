use super::analysis;
use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlKind, SchemaCatalog, SqlBranchJudgment, SqlResidualReason,
    SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::SqlConflictInsertFact;
use std::borrow::Cow;
mod prefix;
pub fn judge(
    file: &str,
    safe: bool,
    call: &EmbeddedSqlCall,
    prepared: Option<&SqlStatementFileFacts>,
    catalog: &SchemaCatalog,
) -> SqlBranchJudgment {
    let sql = call.sql_text.as_deref().unwrap_or_default();
    if safe {
        return SqlBranchJudgment::clear();
    }
    if call.kind == EmbeddedSqlKind::Dynamic && call.variants.is_empty() {
        // Conflict-only preparation omits this call. Judge the known prefix here.
        return prefix::dynamic_prefix_judgment(call, catalog);
    }
    if !analysis::contains_insert_conflict(sql) {
        return if call.sql_text.is_some() {
            SqlBranchJudgment::clear()
        } else {
            SqlBranchJudgment::abstain(SqlResidualReason::UnresolvedSqlFragment)
        };
    }
    let Some(statement) = prepared else {
        return SqlBranchJudgment::abstain(SqlResidualReason::MissingPreparedSqlFacts);
    };
    let Some(locations) = statement.variant_locations.as_ref() else {
        return SqlBranchJudgment::abstain(SqlResidualReason::MissingPreparedSqlFacts);
    };
    let prepared_conflicts = super::gate::prepared_conflicts(locations, statement.parse_failed);
    if statement.parse_failed && prepared_conflicts.conflicts.is_empty() {
        return SqlBranchJudgment::abstain(SqlResidualReason::InvalidSql);
    }
    let inserts: Cow<'_, [SqlConflictInsertFact]> = Cow::Borrowed(prepared_conflicts.conflicts);
    if inserts.is_empty() {
        return SqlBranchJudgment::abstain(SqlResidualReason::UnresolvedConflictStatement);
    }
    let findings =
        analysis::findings_for_inserts(file, call.line as usize, &inserts, catalog, true);
    let mut uncertainty = false;
    for (_, finding) in &findings {
        let target = finding.target.as_deref().unwrap_or_default();
        if matches!(
            target,
            "unresolved-arbiter"
                | "ambiguous-arbiter"
                | "unresolved-source-order"
                | "unanalyzable-sql"
        ) {
            uncertainty = true;
        }
    }
    // A later order finding keeps the branch dependent on an open tail.
    if let Some(survives) = prefix::targetless_survives(&findings) {
        return SqlBranchJudgment::violation(survives);
    }
    if statement.parse_failed && prepared_conflicts.unanalyzable {
        return SqlBranchJudgment::abstain(SqlResidualReason::InvalidSql);
    }
    if uncertainty {
        SqlBranchJudgment::abstain(SqlResidualReason::UnresolvedConflictCatalogOrSource)
    } else {
        SqlBranchJudgment::clear()
    }
}

#[cfg(test)]
mod tests;
