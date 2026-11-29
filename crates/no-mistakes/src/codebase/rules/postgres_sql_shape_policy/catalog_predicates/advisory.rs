use super::{
    locations::CatalogSite, non_row_type, CatalogTable, Checks, RULE_ID, VACUOUS_NOT_NULL_OR,
};
use crate::codebase::postgres::{SqlObligationVerdict, SqlVerdictStatus};

impl Checks<'_> {
    pub(super) fn advise_not_null_or(
        &self,
        file: &str,
        source: Option<&str>,
        location: CatalogSite,
        table: &CatalogTable,
        columns: &[String],
    ) {
        let Some(source) = source.filter(|source| !location.is_disabled(source)) else {
            return;
        };
        for column in columns {
            let Some(entry) = table
                .columns
                .iter()
                .find(|entry| entry.name == *column && !entry.nullable)
            else {
                continue;
            };
            let (status, message) = if non_row_type(&entry.data_type) {
                (
                    SqlVerdictStatus::Violation,
                    format!(
                        "{}.{column} is NOT NULL. Remove its IS NULL arm from the OR predicate.",
                        table.name,
                    ),
                )
            } else {
                (SqlVerdictStatus::Abstain, format!(
                    "Could not verify scalar or array null semantics for {}.{column} of catalog type {}.",
                    table.name, entry.data_type,
                ))
            };
            self.advise(
                file,
                source,
                location.advisory_line,
                VACUOUS_NOT_NULL_OR,
                status,
                message,
            );
        }
    }

    pub(super) fn advise(
        &self,
        file: &str,
        source: &str,
        line: usize,
        subcheck: &str,
        status: SqlVerdictStatus,
        message: String,
    ) {
        let mut starts =
            std::iter::once(0).chain(source.match_indices('\n').map(|(offset, _)| offset + 1));
        let start = starts.nth(line.saturating_sub(1)).unwrap_or(source.len());
        let end = starts.next().unwrap_or(source.len());
        self.facts.record_sql_advisory(SqlObligationVerdict {
            profile: self.opts.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: subcheck.into(),
            file: file.into(),
            span: (start as u32, end as u32),
            status,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![message],
        });
    }
}
