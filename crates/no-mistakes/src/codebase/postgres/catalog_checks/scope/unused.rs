use super::{super::Reports, RuleDef, RuleInput};
use no_mistakes_postgres_engine::catalog::checks::escape_controls;

impl RuleInput {
    // Without replay, only the rule's own scanner uses the saved path.
    pub(super) fn check_saved_path(&self, rule: &RuleDef, reports: &mut Reports) {
        let reason = match rule.rule.as_str() {
            "postgres-json-relation-ids"
                if self.id_key_pattern.is_none() && self.fingerprint_name_pattern.is_none() =>
            {
                "neither idKeyPattern nor fingerprintNamePattern is configured"
            }
            "postgres-required-predicates"
                if self.partition_keys != "require"
                    && self
                        .relations
                        .as_ref()
                        .and_then(serde_yaml::Value::as_sequence)
                        .is_none_or(Vec::is_empty) =>
            {
                "no relations or required partition keys are configured"
            }
            "postgres-sql-shape-policy"
                if !(crate::codebase::rules::rule_set::postgres()
                    .sql_shape_policy
                    .uses_schema_evidence)(&self.banned_shapes) =>
            {
                "none of the selected shapes use a catalog"
            }
            _ => return,
        };
        self.warn_unused_path(rule, reports, reason);
    }

    pub(super) fn warn_unused_path(&self, rule: &RuleDef, reports: &mut Reports, reason: &str) {
        // A shared project path can serve other rules in this project.
        if !self.sql_include_locked {
            reports.warnings.insert(escape_controls(&format!(
                "{} ignores options.schemaCatalogPath {} because {reason}. Remove the path or enable a catalog check.",
                rule.rule, self.schema_catalog_path
            )));
        }
    }
}
