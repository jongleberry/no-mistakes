use super::{MigrationRunner, Options, RULE_ID};
use no_mistakes_rule_kernel::validate_options::{invalid, option};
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
        let reasons = &self.narrower_partial_twin_reasons;
        let blank_reason = reasons
            .iter()
            .any(|(name, reason)| name.trim().is_empty() || reason.trim().is_empty());
        for (broken, key, detail) in [
            (
                !self.schema_catalog_path.is_empty()
                    && !self.use_schema_catalog
                    && !self.sql_include_locked,
                "schemaCatalogPath",
                "schemaCatalogPath requires useSchemaCatalog: true. Remove the path to scan SQL files only",
            ),
            (
                self.advise_narrower_partial_twins && !self.use_schema_catalog,
                "adviseNarrowerPartialTwins",
                "adviseNarrowerPartialTwins requires useSchemaCatalog",
            ),
            (
                self.detect_repeated_definitions && self.use_schema_catalog,
                "detectRepeatedDefinitions",
                "detectRepeatedDefinitions requires SQL-file mode (useSchemaCatalog: false)",
            ),
            (
                self.migration_runner.is_some() && !self.detect_repeated_definitions,
                "migrationRunner",
                "migrationRunner requires detectRepeatedDefinitions: true",
            ),
            (
                blank_reason,
                "narrowerPartialTwinReasons",
                "narrowerPartialTwinReasons requires an index name and a nonempty reason",
            ),
        ] {
            if broken {
                return Err(invalid(RULE_ID, option(key), detail));
            }
        }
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
