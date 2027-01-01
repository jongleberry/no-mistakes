use super::RuleDef;
use anyhow::Result;
use serde_yaml::Value;

pub const RULE_IDS: &[&str] = &[
    "postgres-no-test-state-mutation",
    "postgres-bounded-statements",
    "postgres-explicit-columns",
    "postgres-generated-column-predicates",
    "postgres-no-generated-column-writes",
    "postgres-required-predicates",
    "postgres-sql-shape-policy",
    "postgres-no-offset",
    "postgres-no-duplicate-keyed-lookups",
    "postgres-indexed-predicates",
    "postgres-no-transformed-uuid-predicates",
    "postgres-no-mutable-sql-registry",
    "postgres-no-unbounded-sql-identifier",
    "postgres-conflict-ordering",
    "postgres-lock-written-rows-only",
    "postgres-lock-inventory",
    "postgres-lock-reason",
    "postgres-lock-ordering",
    "postgres-idempotent-insert",
    "postgres-require-query-annotation",
];

pub const ALL_RULE_IDS: &[&str] = &[
    "postgres-no-test-state-mutation",
    "postgres-catalog-counts",
    "postgres-bounded-statements",
    "postgres-explicit-columns",
    "postgres-generated-column-predicates",
    "postgres-no-generated-column-writes",
    "postgres-required-predicates",
    "postgres-sql-shape-policy",
    "postgres-no-offset",
    "postgres-no-duplicate-keyed-lookups",
    "postgres-indexed-predicates",
    "postgres-no-transformed-uuid-predicates",
    "postgres-no-mutable-sql-registry",
    "postgres-no-unbounded-sql-identifier",
    "postgres-conflict-ordering",
    "postgres-lock-written-rows-only",
    "postgres-lock-inventory",
    "postgres-lock-reason",
    "postgres-lock-ordering",
    "postgres-idempotent-insert",
    "postgres-require-query-annotation",
    "postgres-sql-statement-policy",
    "postgres-explain-write-rollback",
    "postgres-json-relation-ids",
    "postgres-grouping-not-aggregation",
];

pub fn validate(rule: &RuleDef) -> Result<()> {
    if ALL_RULE_IDS.contains(&rule.rule.as_str())
        && rule.options.0.get("executorNames").is_some()
        && rule.options.0.get("extraExecutorNames").is_some()
    {
        anyhow::bail!("{} options executorNames and extraExecutorNames cannot both be set; use extraExecutorNames to extend the defaults", rule.rule);
    }
    if !RULE_IDS.contains(&rule.rule.as_str()) {
        return Ok(());
    }
    // Inspect the raw options: deserialized defaults erase an explicit empty list.
    let import = rule.options.0.get("importSpecifier");
    let names = rule.options.0.get("executorNames");
    let extras = rule.options.0.get("extraExecutorNames");
    let helpers = rule.options.0.get("helpers");
    if matches!(
        rule.rule.as_str(),
        "postgres-lock-inventory" | "postgres-lock-reason"
    ) && helpers.is_some_and(|value| {
        !value.is_sequence()
            || value
                .as_sequence()
                .is_some_and(|helpers| !helpers.is_empty())
    }) {
        return Ok(());
    }
    if import.is_some_and(|value| value.as_str().is_some_and(|s| !s.is_empty()))
        || names.is_some_and(Value::is_sequence)
        || extras.is_some_and(Value::is_sequence)
    {
        return Ok(());
    }
    // Let the ordinary option deserializer diagnose malformed supplied shapes.
    if import.is_some_and(|value| !value.is_null() && !value.is_string())
        || names.is_some_and(|value| !value.is_null())
        || extras.is_some_and(|value| !value.is_null())
    {
        return Ok(());
    }
    anyhow::bail!(
        "{} option importSpecifier: set importSpecifier (or executorNames) to select executor calls; set executorNames: [] to scan only SQL files and native SQL",
        rule.rule
    );
}

#[cfg(test)]
mod tests;

/// Filesystem rules whose configured executor projections must be declared at
/// the request boundary before TS/JS fact collection begins.
#[doc(hidden)]
pub const PREPARED_EMBEDDED_SQL_RULE_IDS: &[&str] = &[
    "postgres-idempotent-insert",
    "postgres-conflict-ordering",
    "postgres-lock-written-rows-only",
    "postgres-lock-inventory",
    "postgres-lock-reason",
    "postgres-lock-ordering",
    "postgres-required-predicates",
    "postgres-generated-column-predicates",
    "postgres-explicit-columns",
    "postgres-no-test-state-mutation",
    "postgres-catalog-counts",
    "postgres-bounded-statements",
    "postgres-no-offset",
    "postgres-indexed-predicates",
    "postgres-no-transformed-uuid-predicates",
    "postgres-no-mutable-sql-registry",
    "postgres-no-unbounded-sql-identifier",
    "postgres-sql-shape-policy",
    "postgres-sql-statement-policy",
    "postgres-explain-write-rollback",
    "postgres-no-generated-column-writes",
    "postgres-require-query-annotation",
    "postgres-json-relation-ids",
    "postgres-no-duplicate-keyed-lookups",
    "postgres-grouping-not-aggregation",
];
