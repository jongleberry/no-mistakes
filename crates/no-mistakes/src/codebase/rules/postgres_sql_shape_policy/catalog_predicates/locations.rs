use super::{PreparedSqlFragment, SqlFactSite, SqlStatementFileFacts, RULE_ID};
use crate::codebase::ts_source::{byte_offset_to_line, matching_disable_directive};

pub(super) struct CatalogSite {
    pub finding_line: usize,
    pub advisory_line: usize,
    owner_line: Option<u32>,
}

impl CatalogSite {
    pub(super) fn new(
        statements: &SqlStatementFileFacts,
        fragment: Option<&PreparedSqlFragment>,
        site: &SqlFactSite,
        sql_line: usize,
        source: Option<&str>,
    ) -> Self {
        if let Some(fragment) = fragment {
            let finding_line = fragment
                .line
                .saturating_add(sql_line as u32)
                .saturating_sub(1) as usize;
            let advisory_line = source
                .zip(fragment.physical_sites.get(site))
                .map_or(finding_line, |(source, offset)| {
                    byte_offset_to_line(source, *offset) as usize
                });
            return Self {
                finding_line,
                advisory_line,
                owner_line: Some(fragment.original_line),
            };
        }
        let Some(locations) = &statements.variant_locations else {
            return Self {
                finding_line: sql_line,
                advisory_line: sql_line,
                owner_line: None,
            };
        };
        let advisory_line = locations
            .position(site.clone())
            .filter(|position| {
                position
                    .source_path
                    .as_ref()
                    .is_none_or(|path| path == &statements.path)
            })
            .map_or(locations.original_call_line as usize, |position| {
                position.source_line
            });
        Self {
            finding_line: sql_line,
            advisory_line,
            owner_line: Some(locations.original_call_line),
        }
    }

    pub(super) fn is_disabled(&self, source: &str) -> bool {
        matching_disable_directive(source, Some(self.advisory_line as u32), RULE_ID).is_some()
            || self.owner_line.is_some_and(|line| {
                matching_disable_directive(source, Some(line), RULE_ID).is_some()
            })
    }
}
