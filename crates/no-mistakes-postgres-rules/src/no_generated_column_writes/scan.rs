use super::{catalog, Policy};
pub use findings::{extend_unanalyzable, extend_writes};
pub use history::Catalogs;
use history::{has_history, snapshot_key, snapshots};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlSchemaFileFacts, SqlStatementFileFacts};
pub use positional::{call_anchors, PositionalUncertainty, WriteScan};
use std::path::Path;
pub use verdicts::judge;
mod findings;
mod history;
mod positional;
/// The caller owns source attribution and variant deduplication.
pub type EmitWrite<'a> = dyn FnMut(
        &SqlStatementFileFacts,
        no_mistakes_postgres_engine::statements::SqlFactSite,
        Option<&str>,
        no_mistakes_rule_kernel::finding::RuleFinding,
    ) + 'a;

pub struct Evaluation<'a> {
    schema: &'a [&'a SqlSchemaFileFacts],
    baseline: catalog::LiveTables<'a>,
    finals: Catalogs,
    opts: &'a Policy,
}
impl<'a> Evaluation<'a> {
    pub fn prepare(
        schema: &'a [&'a SqlSchemaFileFacts],
        snapshot: Option<&'a SchemaCatalog>,
        opts: &'a Policy,
        mut stale: impl FnMut(&str, usize, String, Option<String>, Option<String>),
    ) -> anyhow::Result<Self> {
        let baseline = snapshot
            .map(|snapshot| catalog::before_migrations(snapshot, schema))
            .transpose()?
            .unwrap_or_default();
        let tables = catalog::live_tables(schema, &baseline);
        let finals = Catalogs::build(&tables, opts);
        catalog::stale_extra_findings_from_tables(
            &tables,
            &opts.extra_generated_columns,
            &mut stale,
        );
        catalog::stale_trigger_findings(&tables, &opts.trigger_maintained_columns, &mut stale);
        Ok(Self {
            schema,
            baseline,
            finals,
            opts,
        })
    }
    pub fn should_scan(&self) -> bool {
        !self.finals.combined.is_empty() || self.schema.iter().any(|file| has_history(file))
    }
    pub fn lookup<'b>(
        &'b self,
        path: &Path,
        statements: &[SqlStatementFileFacts],
    ) -> FileCatalogs<'b> {
        let schema = self.schema;
        let finals = &self.finals;
        let opts = self.opts;
        let baseline = &self.baseline;
        // Migrations that define schema are matched against the catalog as of each write.
        let history = schema
            .iter()
            .copied()
            .find(|file| file.path == path && has_history(file));
        let snapshots = history
            .map(|file| snapshots(schema, file, statements, opts, baseline))
            .unwrap_or_default();
        FileCatalogs {
            history,
            snapshots,
            finals,
        }
    }
}

pub struct FileCatalogs<'a> {
    history: Option<&'a SqlSchemaFileFacts>,
    snapshots: std::collections::BTreeMap<history::SnapshotKey, Catalogs>,
    finals: &'a Catalogs,
}
impl FileCatalogs<'_> {
    pub fn at(&self, line: usize, column: usize) -> &Catalogs {
        self.history
            .and_then(|file| self.snapshots.get(&snapshot_key(file, line, column)))
            .unwrap_or(self.finals)
    }
    pub fn has_tracked_columns(&self, line: usize, column: usize) -> bool {
        !self.at(line, column).combined.is_empty()
    }
}
#[cfg(test)]
mod tests;
mod verdicts;
