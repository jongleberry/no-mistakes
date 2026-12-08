use super::{MigrationRunner, Options, RULE_ID};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RuleOptions {
    pub schema_catalog_path: String,
    pub use_schema_catalog: bool,
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub allow_directive: String,
    pub allowed_indexes: Vec<String>,
    pub advise_narrower_partial_twins: bool,
    pub narrower_partial_twin_reasons: BTreeMap<String, String>,
    pub detect_repeated_definitions: bool,
    pub migration_runner: Option<MigrationRunner>,
}

impl RuleOptions {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.use_schema_catalog || !self.schema_catalog_path.is_empty(),
            "{RULE_ID}: useSchemaCatalog requires schemaCatalogPath"
        );
        anyhow::ensure!(
            !self.advise_narrower_partial_twins || self.use_schema_catalog,
            "{RULE_ID}: adviseNarrowerPartialTwins requires useSchemaCatalog"
        );
        anyhow::ensure!(
            !self.detect_repeated_definitions || !self.use_schema_catalog,
            "{RULE_ID}: detectRepeatedDefinitions requires SQL-file mode (useSchemaCatalog: false)"
        );
        anyhow::ensure!(
            self.migration_runner.is_none() || self.detect_repeated_definitions,
            "{RULE_ID}: migrationRunner requires detectRepeatedDefinitions: true"
        );
        anyhow::ensure!(
            self.narrower_partial_twin_reasons
                .iter()
                .all(|(name, reason)| !name.trim().is_empty() && !reason.trim().is_empty()),
            "{RULE_ID}: narrowerPartialTwinReasons requires an index name and a nonempty reason"
        );
        Ok(())
    }

    pub fn eval_options(&self) -> Options {
        let mut eval = Options::new(
            &self.allow_directive,
            self.allowed_indexes.iter().cloned(),
            self.detect_repeated_definitions,
        );
        eval.migration_runner = self.migration_runner.unwrap_or_default();
        eval
    }
}
