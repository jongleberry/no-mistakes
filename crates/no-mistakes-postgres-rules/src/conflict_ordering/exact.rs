use super::analysis;
use anyhow::{Context, Result};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub const UNPARSEABLE_MESSAGE: &str =
    "keep INSERT ... ON CONFLICT SQL statically parseable so canonical ordering can be checked";

/// Preserve the exact-call finding shape while reusing the request's one SQL
/// parse and conflict projection.
pub fn findings(
    file: &str,
    line: usize,
    sql: &str,
    statement: &SqlStatementFileFacts,
    catalog: &SchemaCatalog,
    fail_unanalyzable: bool,
) -> Result<Vec<RuleFinding>> {
    findings_with_gap(
        file,
        line,
        sql,
        statement,
        catalog,
        fail_unanalyzable,
        |_| {},
    )
}

/// Same as `findings`, invoking `on_unparseable` only for the parse-failure row.
pub fn findings_with_gap(
    file: &str,
    line: usize,
    sql: &str,
    statement: &SqlStatementFileFacts,
    catalog: &SchemaCatalog,
    fail_unanalyzable: bool,
    mut on_unparseable: impl FnMut(&mut RuleFinding),
) -> Result<Vec<RuleFinding>> {
    let locations = locations(statement, file, line)?;
    let prepared = super::gate::prepared_conflicts(locations, statement.parse_failed);
    let mut findings = Vec::new();
    if prepared.unanalyzable && fail_unanalyzable && analysis::contains_insert_conflict(sql) {
        let mut row = analysis::finding(file, line, "unanalyzable-sql", UNPARSEABLE_MESSAGE);
        on_unparseable(&mut row);
        findings.push(row);
    }
    findings.extend(
        analysis::findings_for_inserts(file, line, prepared.conflicts, catalog, fail_unanalyzable)
            .into_iter()
            .map(|(_, finding)| finding),
    );
    Ok(findings)
}

pub fn locations<'a>(
    statement: &'a SqlStatementFileFacts,
    file: &str,
    line: usize,
) -> Result<&'a no_mistakes_postgres_engine::statements::SqlVariantLocations> {
    statement.variant_locations.as_ref().with_context(|| {
        format!(
            "{}: prepared SQL conflict locations are missing for {file}:{line}",
            super::RULE_ID
        )
    })
}

#[cfg(test)]
mod tests;
