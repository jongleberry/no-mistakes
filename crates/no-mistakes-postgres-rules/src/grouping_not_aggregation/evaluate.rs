use super::{evaluate_query, RULE_ID};
use anyhow::Result;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statements::SqlFactSite;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::Path;

#[derive(Debug)]
pub struct GroupingSiteFinding {
    pub statement_index: usize,
    pub site: SqlFactSite,
    pub finding: RuleFinding,
}

pub fn evaluate_statements(
    statements: &[SqlStatementFileFacts],
    path: &Path,
    file: &str,
    source: &str,
    sources: &impl RuleSources,
    catalog: &SchemaCatalog,
) -> Result<Vec<GroupingSiteFinding>> {
    let mut findings = Vec::new();
    for (statement_index, statement) in statements.iter().enumerate() {
        for (query_index, query) in statement.grouping_queries.iter().enumerate() {
            for finding in evaluate_query(&query.query, catalog, &query.parameter_sites) {
                let site = query
                    .sites
                    .iter()
                    .position(|site| *site == finding.site)
                    .expect("grouping query owns every recognized SELECT site");
                let line = finding.site.0.max(1);
                let site = SqlFactSite::Grouping(query_index, site);
                let column = column_label(
                    statement,
                    site.clone(),
                    finding.site.1,
                    path,
                    source,
                    sources,
                )?;
                findings.push(GroupingSiteFinding {
                    statement_index,
                    site,
                    finding: RuleFinding {
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                        rule: RULE_ID.into(),
                        file: file.to_string(),
                        line,
                        message: format!(
                            "{file}:{line}: [{}] {} ({column})",
                            finding.code, finding.message
                        ),
                        import: None,
                        target: Some(finding.code.into()),
                    },
                });
            }
        }
    }
    Ok(findings)
}

pub fn column_label(
    record: &SqlStatementFileFacts,
    site: SqlFactSite,
    sql_column: usize,
    path: &Path,
    source: &str,
    sources: &impl RuleSources,
) -> Result<String> {
    let position = record
        .variant_locations
        .as_ref()
        .and_then(|locations| locations.position(site));
    if let Some(position) = position {
        if let Some(offset) = position.source_offset {
            let foreign = position
                .source_path
                .as_ref()
                .filter(|origin| origin.as_path() != path)
                .map(|origin| sources.read_source_path(origin))
                .transpose()?;
            if let Some(prefix) = foreign.as_deref().unwrap_or(source).get(..offset) {
                let column = prefix
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .count()
                    + 1;
                return Ok(format!("source column {column}"));
            }
        }
    }
    Ok(format!("SQL column {sql_column}"))
}

#[cfg(test)]
mod column_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod review_tests;
