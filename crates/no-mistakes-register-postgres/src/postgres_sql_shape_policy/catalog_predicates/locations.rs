use super::{PreparedSqlFragment, SqlFactSite, SqlStatementFileFacts, RULE_ID};
use no_mistakes_core::codebase::ts_source::{byte_offset_to_line, written_disable_directive};
use std::path::Path;

pub(super) struct CatalogSite<'a> {
    pub finding_line: usize,
    advisory_line: usize,
    pub advisory_path: Option<&'a Path>,
    pub(super) advisory_offset: Option<usize>,
    pub(super) fragment_sql: Option<&'a str>,
    pub(super) call_index: Option<usize>,
    pub(super) native_position: Option<(usize, usize)>,
    owner_line: Option<u32>,
}

impl<'a> CatalogSite<'a> {
    pub(super) fn new(
        statements: &'a SqlStatementFileFacts,
        fragment: Option<&'a PreparedSqlFragment>,
        site: &SqlFactSite,
        sql_line: usize,
        source: Option<&str>,
    ) -> Self {
        if let Some(fragment) = fragment {
            let finding_line = fragment
                .line
                .saturating_add(sql_line as u32)
                .saturating_sub(1) as usize;
            let offset = fragment
                .enumerated
                .then(|| fragment.physical_sites.get(site))
                .flatten();
            let advisory_line = source.zip(offset).map_or(finding_line, |(source, offset)| {
                byte_offset_to_line(source, *offset) as usize
            });
            return Self {
                finding_line,
                advisory_line,
                advisory_path: None,
                advisory_offset: offset.copied(),
                fragment_sql: Some(fragment.sql.as_ref()),
                call_index: None,
                native_position: None,
                owner_line: Some(fragment.original_line),
            };
        }
        let Some(locations) = &statements.variant_locations else {
            return Self {
                finding_line: sql_line,
                advisory_line: sql_line,
                advisory_path: None,
                advisory_offset: None,
                fragment_sql: None,
                call_index: None,
                native_position: match site {
                    SqlFactSite::CatalogPredicate(select, predicate) => statements
                        .selects
                        .get(*select)
                        .and_then(|select| select.catalog_predicates.get(*predicate))
                        .map(|predicate| (predicate.line, predicate.column)),
                    SqlFactSite::Insert(index) => statements
                        .inserts
                        .get(*index)
                        .map(|insert| (insert.line, insert.column)),
                    SqlFactSite::RangeSweep(index) => statements
                        .range_sweeps
                        .get(*index)
                        .map(|sweep| (sweep.line, sweep.column)),
                    _ => None,
                },
                owner_line: (statements.origin_line > 0).then_some(statements.origin_line as u32),
            };
        };
        let position = locations.position(site.clone());
        let advisory_line = position.map_or(locations.original_call_line as usize, |position| {
            position.source_line
        });
        let advisory_path = position
            .and_then(|position| position.source_path.as_deref())
            .filter(|path| *path != statements.path);
        Self {
            finding_line: sql_line,
            advisory_line,
            advisory_path,
            advisory_offset: position.and_then(|position| position.source_offset),
            fragment_sql: None,
            call_index: Some(locations.call_index),
            native_position: None,
            owner_line: Some(locations.original_call_line),
        }
    }

    pub(super) fn owner_directive_line(&self, source: &str) -> Option<usize> {
        self.owner_line
            .filter(|line| written_disable_directive(source, Some(*line), RULE_ID).is_some())
            .map(|line| line as usize)
    }

    pub(super) fn line(&self) -> usize {
        self.advisory_line
    }
}
