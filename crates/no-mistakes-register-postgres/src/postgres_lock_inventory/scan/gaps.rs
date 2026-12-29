use super::{CompiledOptions, FxHashSet, Path, Result, SqlFactContext};
use no_mistakes_core::codebase::postgres::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind,
};
use no_mistakes_core::codebase::ts_source::byte_offset_to_line;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Gaps(BTreeMap<PathBuf, BTreeSet<(u32, u32)>>);

impl Gaps {
    // Profiles can be shared across rules with different file scopes. Select
    // the last visible use only once this inventory's scope is known.
    pub(super) fn collect(
        options: &CompiledOptions,
        facts: &dyn SqlFactContext,
        scanned: &FxHashSet<&Path>,
    ) -> Result<Self> {
        let mut gaps = Self::default();
        if !options.scans_executors() {
            return Ok(gaps);
        }
        for path in scanned {
            if facts
                .prepared()
                .ts
                .get(path)
                .is_none_or(|file| file.parse_error.is_some())
            {
                continue;
            }
            let embedded = facts.embedded_sql(path, &options.embedded)?;
            for route in &embedded.inventory_helpers.gap_paths {
                if let Some((owner, span)) = route
                    .iter()
                    .rev()
                    .find(|(file, _)| scanned.contains(file.as_path()))
                {
                    gaps.0.entry(owner.clone()).or_default().insert(*span);
                }
            }
        }
        Ok(gaps)
    }

    pub(super) fn append(
        &self,
        path: &Path,
        embedded: &EmbeddedSqlFileFacts,
        source: &str,
        calls: &mut Vec<EmbeddedSqlCall>,
    ) {
        for &span in self.0.get(path).into_iter().flatten() {
            if let Some(call) = embedded
                .calls
                .iter()
                .find(|call| call.execution_range == span)
            {
                if embedded.inventory_helpers.covered_spans.contains(&span)
                    && call.is_unanalyzable()
                {
                    calls.push(call.clone());
                }
                continue;
            }
            calls.push(EmbeddedSqlCall {
                execution_range: span,
                result_type_range: embedded.inventory_helpers.result_types.get(&span).copied(),
                line: byte_offset_to_line(source, span.0 as usize),
                kind: EmbeddedSqlKind::Dynamic,
                ..Default::default()
            });
        }
    }
}

pub(crate) fn helper_call_statements(
    calls: &[no_mistakes_core::codebase::postgres::EmbeddedSqlCall],
) -> Vec<no_mistakes_core::codebase::postgres::statement_facts::SqlStatementFileFacts> {
    let synthetic = no_mistakes_core::codebase::postgres::EmbeddedSqlFileFacts {
        calls: calls.to_vec(),
        ..Default::default()
    };
    no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_policy(
        &synthetic,
        false,
        false,
        no_mistakes_core::codebase::postgres::statement_facts::SqlLocationDemand::Full,
        no_mistakes_core::codebase::postgres::statements::StatementPolicySources {
            collect_lock_inventory: true,
            ..Default::default()
        },
    )
}
