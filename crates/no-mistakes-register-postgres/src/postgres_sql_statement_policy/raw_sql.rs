use super::sql_rel;
use crate::postgres::{statements::SqlFactSite, EmbeddedSqlFileFacts, SqlStatementFileFacts};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::PostgresFindings;
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_postgres_rules::sql_statement_policy::{self as evaluator, CompiledOptions};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct CoveredExecutorSites {
    offsets: FxHashMap<String, Vec<usize>>,
    fallback_lines: FxHashMap<String, Vec<usize>>,
}

impl CoveredExecutorSites {
    pub(super) fn record(
        &mut self,
        root: &Path,
        rel: &str,
        embedded: &EmbeddedSqlFileFacts,
        file: &SqlStatementFileFacts,
        site: SqlFactSite,
    ) {
        let Some(locations) = &file.variant_locations else {
            return;
        };
        let Some(position) = locations.position(site) else {
            return;
        };
        let target_file = position
            .source_path
            .as_ref()
            .map(|path| sql_rel(root, path))
            .unwrap_or_else(|| rel.to_string());
        let offset = position.source_offset.or_else(|| {
            let call = embedded.calls.get(locations.call_index)?;
            let sql = call.sql_text.as_deref()?;
            call.source_offset_at_sql_position(sql, position.sql_line, position.sql_column)
        });
        if let Some(offset) = offset {
            self.offsets.entry(target_file).or_default().push(offset);
        } else {
            self.fallback_lines
                .entry(target_file)
                .or_default()
                .push(position.source_line);
        }
    }

    fn covers(&self, file: &str, line: usize, span_start: usize, span_end: usize) -> bool {
        self.offsets.get(file).is_some_and(|offsets| {
            offsets
                .iter()
                .any(|&offset| offset >= span_start && offset < span_end)
        }) || self
            .fallback_lines
            .get(file)
            .is_some_and(|lines| lines.contains(&line))
    }
}

pub(super) fn append_findings(
    root: &Path,
    files: &[PathBuf],
    prepared: &CheckFactMap,
    policy: &CompiledOptions,
    covered: &CoveredExecutorSites,
    findings: &mut PostgresFindings,
) {
    if !policy.report_raw_sql_literals {
        return;
    }
    for path in files
        .iter()
        .filter(|path| no_mistakes_core::codebase::dependencies::extract::is_indexable(path))
    {
        let Some(file_facts) = prepared.ts.get(path) else {
            continue;
        };
        if file_facts.parse_error.is_some() {
            continue;
        }
        let Some(sites) = file_facts.postgres_if_present().and_then(|pg| {
            pg.raw_sql_literals
                .iter()
                .find(|(exempt, _)| *exempt == policy.raw_sql_exempt_calls)
                .map(|(_, sites)| sites)
        }) else {
            continue;
        };
        let rel = sql_rel(root, path);
        for site in sites {
            if !covered.covers(&rel, site.line, site.span_start, site.span_end) {
                findings.push_at(
                    evaluator::raw_sql_literal_finding(&rel, site.line),
                    Some(site.span_start),
                );
            }
        }
    }
}
