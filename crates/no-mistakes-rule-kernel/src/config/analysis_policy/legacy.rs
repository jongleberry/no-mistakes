use super::super::rules::RuleDef;
use super::{rule_option, Unanalyzable};
use anyhow::Result;

pub(in crate::config) fn always_reports_unresolved_sql(rule: &str) -> bool {
    matches!(
        rule,
        "postgres-lock-inventory" | "postgres-indexed-predicates"
    )
}

pub fn validate_inventory_policy(rule: &RuleDef) -> Result<()> {
    if always_reports_unresolved_sql(&rule.rule) {
        for key in ["unanalyzable", "unanalyzableSql"] {
            anyhow::ensure!(
                rule.options.0.get(key).is_none(),
                "{} does not support options.{key} because unresolved SQL is always reported",
                rule.rule
            );
        }
    }
    Ok(())
}

pub fn legacy_policy(rule: &RuleDef) -> Result<Option<Unanalyzable>> {
    if !sql_policy_rule(&rule.rule) {
        if legacy_sql_options(&rule.rule) {
            // Project scope historically copied this key to rules that ignored
            // it. Those opaque payloads must remain valid at maximum effort,
            // but the legacy `fail` spelling still selects report behavior.
            return Ok(rule.options.0.get("unanalyzableSql").and_then(|value| {
                value
                    .as_str()
                    .and_then(|text| normalized_sql_policy(text, Some(Unanalyzable::Report)))
                    .or_else(|| serde_yaml::from_value(value.clone()).ok())
            }));
        }
        return rule_option(rule, "unanalyzableSql");
    }
    let Some(value) = rule
        .options
        .0
        .get("unanalyzableSql")
        .and_then(serde_yaml::Value::as_str)
    else {
        return Ok(None);
    };
    let mode = if rule.rule == "postgres-require-query-annotation" {
        match value {
            "report" => Some(Unanalyzable::Report),
            "advise" => Some(Unanalyzable::Advise),
            "ignore" => Some(Unanalyzable::Ignore),
            _ => None,
        }
    } else if rule.rule == "postgres-lock-reason" {
        match value {
            "report" | "fail" => Some(Unanalyzable::Report),
            "advise" => Some(Unanalyzable::Advise),
            "ignore" => Some(Unanalyzable::Ignore),
            _ => None,
        }
    } else {
        normalized_sql_policy(
            value,
            (rule.rule == "postgres-grouping-not-aggregation").then_some(Unanalyzable::Advise),
        )
    };
    Ok(mode)
}

pub fn project_sql_policy(value: &str) -> Option<Unanalyzable> {
    normalized_sql_policy(value, Some(Unanalyzable::Report))
}

fn normalized_sql_policy(value: &str, report_mode: Option<Unanalyzable>) -> Option<Unanalyzable> {
    match value.trim().to_ascii_lowercase().as_str() {
        "fail" | "" => Some(Unanalyzable::Report),
        "report" => report_mode,
        "advise" => Some(Unanalyzable::Advise),
        "ignore" => Some(Unanalyzable::Ignore),
        _ => None,
    }
}

pub fn validate_low_alias(rule: &RuleDef) -> Result<()> {
    if rule.options.0.get("unanalyzableSql").is_some() && legacy_policy(rule)?.is_none() {
        anyhow::bail!("{}: invalid options.unanalyzableSql", rule.rule);
    }
    Ok(())
}

pub fn legacy_sql_options(rule: &str) -> bool {
    rule.starts_with("postgres-")
}

pub fn sql_policy_rule(rule: &str) -> bool {
    matches!(
        rule,
        "postgres-bounded-statements"
            | "postgres-catalog-counts"
            | "postgres-conflict-ordering"
            | "postgres-explicit-columns"
            | "postgres-generated-column-predicates"
            | "postgres-grouping-not-aggregation"
            | "postgres-idempotent-insert"
            | "postgres-lock-ordering"
            | "postgres-lock-reason"
            | "postgres-lock-written-rows-only"
            | "postgres-no-duplicate-keyed-lookups"
            | "postgres-no-generated-column-writes"
            | "postgres-no-offset"
            | "postgres-no-transformed-uuid-predicates"
            | "postgres-require-query-annotation"
            | "postgres-required-predicates"
            | "postgres-sql-shape-policy"
            | "postgres-sql-statement-policy"
            | "postgres-no-test-state-mutation"
            | "postgres-no-mutable-sql-registry"
            | "postgres-no-unbounded-sql-identifier"
    )
}

pub fn canonical_sql_policy(rule: &str, policy: Unanalyzable) -> &'static str {
    match policy {
        Unanalyzable::Report | Unanalyzable::Error
            if rule == "postgres-grouping-not-aggregation" =>
        {
            "advise"
        }
        Unanalyzable::Report | Unanalyzable::Error
            if rule == "postgres-require-query-annotation" =>
        {
            "report"
        }
        Unanalyzable::Report | Unanalyzable::Error => "fail",
        Unanalyzable::Advise => "advise",
        Unanalyzable::Ignore => "ignore",
    }
}

pub fn default_unanalyzable(rule: &str) -> Unanalyzable {
    if matches!(
        rule,
        "no-cross-package-relative-imports"
            | "config-path-references"
            | "vitest-ci-path-coverage"
            | "no-placeholder-never-type-reexports"
            | "no-fresh-idempotency-key-in-retry"
            | "playwright-consistent-component-attribute"
    ) {
        Unanalyzable::Advise
    } else {
        Unanalyzable::Report
    }
}
