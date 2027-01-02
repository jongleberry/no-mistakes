//! Replay safety over the statements and trigger history of one rule application.
use no_mistakes_postgres_engine::rule_options::unrecoverable_sql;
use no_mistakes_postgres_engine::{
    on_conflict::{
        catalog_triggers, judge_file_with_prepared_triggers, ConstraintReplays, InstalledTriggers,
    },
    statements::SqlFactSite,
    EmbeddedSqlFileFacts, IdempotentCatalog, SchemaCatalog, SqlSchemaFileFacts,
    SqlStatementFileFacts, SqlTriggerFact,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub mod batch;
mod compile;
pub use compile::{compile_options, CompiledOptions};

#[cfg(test)]
mod batch_tests;
mod options;
mod policy;
#[cfg(test)]
mod tests;

pub use batch::{
    evaluate_sql_batch, BatchPolicyOptions, BatchReport, SqlInput, SqlParseDiagnostic,
};
pub use no_mistakes_postgres_engine::on_conflict::judge_subcheck;
pub use options::Options;
pub use policy::Policy;

pub const RULE_ID: &str = "postgres-idempotent-insert";

pub fn combined_triggers<'a>(
    policy: &Policy,
    schema_catalog: Option<&SchemaCatalog>,
    files: impl IntoIterator<Item = &'a SqlStatementFileFacts>,
) -> Vec<SqlTriggerFact> {
    if !policy.check_triggers {
        return Vec::new();
    }
    let mut triggers = schema_catalog.map(catalog_triggers).unwrap_or_default();
    triggers.extend(policy.triggers(files));
    triggers
}

pub struct Evaluation<'a> {
    catalog: IdempotentCatalog<'a>,
    installed: Option<InstalledTriggers<'a>>,
    fail_unanalyzable: bool,
    replays: ConstraintReplays,
}

impl<'a> Evaluation<'a> {
    pub fn new(
        policy: &'a Policy,
        schema: &'a [SqlSchemaFileFacts],
        triggers: &'a [SqlTriggerFact],
        fail_unanalyzable: bool,
    ) -> Self {
        Self::with_schema_catalog(policy, schema, None, triggers, fail_unanalyzable)
    }

    pub fn with_schema_catalog(
        policy: &'a Policy,
        schema: &'a [SqlSchemaFileFacts],
        schema_catalog: Option<&'a SchemaCatalog>,
        triggers: &'a [SqlTriggerFact],
        fail_unanalyzable: bool,
    ) -> Self {
        let catalog = IdempotentCatalog {
            schema,
            schema_catalog,
            triggers,
            replay_safe: &policy.replay_safe,
            check_convergence: policy.check_convergence,
            check_volatility: policy.check_volatility,
            check_arbiter: policy.check_arbiter,
            check_triggers: policy.check_triggers,
            check_generated: policy.check_generated,
            trigger_writes: &policy.trigger_writes,
            replays: None,
        };
        let installed = catalog
            .check_triggers
            .then(|| InstalledTriggers::with_schema_catalog(catalog.triggers, schema_catalog));

        let replays = ConstraintReplays::new(schema_catalog);
        Self {
            catalog,
            installed,
            fail_unanalyzable,
            replays,
        }
    }
    pub fn with_declared_schema(mut self, schema: Option<&str>) -> Self {
        self.replays = self.replays.or_declared_schema(schema);
        self
    }
    /// Embedded verdicts see the final installation state, unlike statements in migrations.
    pub fn final_triggers(&self) -> Vec<SqlTriggerFact> {
        let mut final_triggers: Vec<_> = self
            .installed
            .as_ref()
            .into_iter()
            .flat_map(|prepared| prepared.final_state().cloned())
            .collect();
        final_triggers.sort_by(|left, right| {
            left.source_path
                .cmp(&right.source_path)
                .then(left.line.cmp(&right.line))
                .then(left.name.cmp(&right.name))
        });

        final_triggers
    }
    pub fn verdict_catalog<'b>(&'b self, triggers: &'b [SqlTriggerFact]) -> IdempotentCatalog<'b> {
        IdempotentCatalog {
            triggers,
            replays: Some(&self.replays),
            ..self.catalog
        }
    }
    pub fn unrecoverable(
        &self,
        rel: &str,
        file: &EmbeddedSqlFileFacts,
        mut emit: impl FnMut(usize, RuleFinding),
    ) {
        if !self.fail_unanalyzable {
            return;
        }
        for (index, call) in file.calls.iter().enumerate() {
            if call.is_unanalyzable() {
                let message =
                    unrecoverable_sql("executed INSERT SQL is not statically recoverable");
                emit(index, finding(rel, call.line.max(1) as usize, &message));
            }
        }
    }
    pub fn evaluate(
        &self,
        rel: &str,
        file: &SqlStatementFileFacts,
        mut emit: impl FnMut(SqlFactSite, RuleFinding),
    ) {
        // A replayed migration is history: the end state does not describe the
        // schema or the triggers it ran against, so only its statements apply.
        let replayed = self
            .catalog
            .schema_catalog
            .is_some_and(|catalog| catalog.replayed_file(rel));
        let has_inserts = !file.inserts.is_empty() || !file.dynamic_execute_inserts.is_empty();
        let history = (replayed && has_inserts).then(|| {
            self.catalog
                .triggers
                .iter()
                .filter(|trigger| !trigger.source_path.as_os_str().is_empty())
                .cloned()
                .collect::<Vec<_>>()
        });
        let history_replays = replayed.then(|| self.replays.for_history());
        let mut catalog = self.verdict_catalog(history.as_deref().unwrap_or(self.catalog.triggers));
        if replayed {
            catalog.schema_catalog = None;
            catalog.replays = history_replays.as_ref();
        }
        let positioned = history
            .as_deref()
            .filter(|_| catalog.check_triggers)
            .map(|triggers| InstalledTriggers::with_schema_catalog(triggers, None));
        let installed = positioned.as_ref().or(self.installed.as_ref());
        let judged = if !self.fail_unanalyzable
            && (file.parse_failed || !file.dynamic_execute_parse_failures.is_empty())
        {
            let mut recoverable = file.clone();
            recoverable.parse_failed = false;
            recoverable.dynamic_execute_parse_failures.clear();
            judge_file_with_prepared_triggers(&recoverable, &catalog, installed)
        } else {
            judge_file_with_prepared_triggers(file, &catalog, installed)
        };

        for (site, line, message) in judged {
            emit(site, finding(rel, line, &message));
        }
    }
}
fn finding(file: &str, line: usize, message: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some("insert".to_string()),
    }
}
