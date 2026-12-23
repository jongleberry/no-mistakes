use super::Options;
use no_mistakes_postgres_engine::{
    on_conflict::unchecked_without_tables, SqlSchemaFileFacts, SqlStatementFileFacts,
    SqlTriggerFact,
};

pub struct Policy {
    pub(super) scan_embedded: bool,
    pub(super) check_convergence: bool,
    pub(super) check_volatility: bool,
    pub(super) check_arbiter: bool,
    pub(super) check_triggers: bool,
    pub(super) check_generated: bool,
    pub(super) replay_safe: Vec<String>,
    pub(super) trigger_writes: Vec<(String, Vec<String>)>,
}
impl From<&Options> for Policy {
    fn from(opts: &Options) -> Self {
        Self {
            scan_embedded: opts.scan_embedded,
            check_convergence: opts.check_convergence,
            check_volatility: opts.check_volatility,
            check_arbiter: opts.check_arbiter,
            check_triggers: opts.check_triggers,
            check_generated: opts.check_generated,
            replay_safe: opts.replay_safe_trigger_functions.clone(),
            trigger_writes: opts
                .trigger_written_columns
                .iter()
                .map(|(name, columns)| (name.clone(), columns.clone()))
                .collect(),
        }
    }
}
impl Policy {
    pub fn scans_embedded(&self) -> bool {
        self.scan_embedded
    }
    /// Whether the enabled generated-arbiter check says nothing about an upsert in `file`.
    pub fn leaves_generated_unchecked(
        &self,
        file: &SqlStatementFileFacts,
        schema: &[SqlSchemaFileFacts],
    ) -> bool {
        self.check_generated && unchecked_without_tables(file, schema)
    }
    pub fn checks(&self) -> Vec<String> {
        let mut checks = vec!["replay-guard".to_string()];
        for (enabled, name) in [
            (self.check_arbiter, "arbiter"),
            (self.check_convergence, "convergence"),
            (self.check_volatility, "volatility"),
            (self.check_generated, "generated-arbiter"),
            (self.check_triggers, "trigger-replay"),
        ] {
            if enabled {
                checks.push(name.to_string());
            }
        }

        checks
    }
    pub fn triggers<'a>(
        &self,
        files: impl IntoIterator<Item = &'a SqlStatementFileFacts>,
    ) -> Vec<SqlTriggerFact> {
        if !self.check_triggers {
            return Vec::new();
        }
        files
            .into_iter()
            .flat_map(|file| {
                file.triggers
                    .iter()
                    .chain(&file.dynamic_execute_triggers)
                    .cloned()
                    .map(|mut trigger| {
                        if trigger.source_path.as_os_str().is_empty() {
                            trigger.source_path.clone_from(&file.path);
                        }
                        trigger
                    })
            })
            .collect()
    }
}
