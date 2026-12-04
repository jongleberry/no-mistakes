use super::*;

pub(in super::super) fn validate_inventory_policy(rule: &RuleDef) -> Result<()> {
    if rule.rule == "postgres-lock-inventory" {
        for key in ["unanalyzable", "unanalyzableSql"] {
            anyhow::ensure!(
                rule.options.get(key).is_none(),
                "{} does not support options.{key} because unresolved SQL is always reported",
                rule.rule
            );
        }
    }
    Ok(())
}

pub(super) fn legacy_policy(rule: &RuleDef) -> Result<Option<Unanalyzable>> {
    if !sql_policy_rule(&rule.rule) {
        if legacy_sql_options(&rule.rule) {
            // Project scope historically copied this key to rules that ignored
            // it. Those opaque payloads must remain valid at maximum effort.
            return Ok(rule
                .options
                .get("unanalyzableSql")
                .and_then(|value| serde_yaml::from_value(value.clone()).ok()));
        }
        return option(rule, "unanalyzableSql");
    }
    let Some(value) = rule
        .options
        .get("unanalyzableSql")
        .and_then(serde_yaml::Value::as_str)
    else {
        return Ok(None);
    };
    let mode = if rule.rule == "postgres-require-query-annotation" {
        match value {
            "report" => Some(Unanalyzable::Report),
            "error" => Some(Unanalyzable::Error),
            "advise" => Some(Unanalyzable::Advise),
            "ignore" => Some(Unanalyzable::Ignore),
            _ => None,
        }
    } else if rule.rule == "postgres-lock-reason" {
        match value {
            "report" | "fail" => Some(Unanalyzable::Report),
            "error" => Some(Unanalyzable::Error),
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

pub(in super::super) fn project_sql_policy(value: &str) -> Option<Unanalyzable> {
    normalized_sql_policy(value, Some(Unanalyzable::Report))
}

fn normalized_sql_policy(value: &str, report_mode: Option<Unanalyzable>) -> Option<Unanalyzable> {
    match value.trim().to_ascii_lowercase().as_str() {
        "fail" | "" => Some(Unanalyzable::Report),
        "error" => Some(Unanalyzable::Error),
        "report" => report_mode,
        "advise" => Some(Unanalyzable::Advise),
        "ignore" => Some(Unanalyzable::Ignore),
        _ => None,
    }
}

pub(crate) fn validate_low_alias(rule: &RuleDef) -> Result<()> {
    if rule.options.get("unanalyzableSql").is_some() && legacy_policy(rule)?.is_none() {
        anyhow::bail!("{}: invalid options.unanalyzableSql", rule.rule);
    }
    Ok(())
}

pub(super) fn default_unanalyzable(rule: &str) -> Unanalyzable {
    if rule == crate::codebase::rules::NO_CROSS_PACKAGE_RELATIVE_IMPORTS
        || crate::codebase::rules::cross_module::RULES.contains(&rule)
    {
        Unanalyzable::Advise
    } else {
        Unanalyzable::Report
    }
}

pub(in super::super) fn legacy_sql_options(rule: &str) -> bool {
    rule.starts_with("postgres-")
}

pub(in super::super) fn sql_policy_rule(rule: &str) -> bool {
    matches!(
        rule,
        "postgres-bounded-statements"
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

impl NoMistakesConfig {
    #[doc(hidden)]
    pub fn delegate_sql_gaps_to_baseline(&mut self) -> Result<()> {
        for rule in self.rules.iter_mut().filter(|rule| {
            rule.enabled
                && (sql_policy_rule(&rule.rule)
                    || crate::codebase::rules::postgres_unanalyzable_schema::RULE_IDS
                        .contains(&rule.rule.as_str()))
        }) {
            if sql_policy_rule(&rule.rule) && (rule.options.is_null() || rule.options.is_mapping())
            {
                validate_low_alias(rule)?;
                if matches!(
                    rule.rule.as_str(),
                    "postgres-lock-written-rows-only"
                        | "postgres-lock-reason"
                        | "postgres-sql-shape-policy"
                        | "postgres-no-generated-column-writes"
                ) {
                    rule.delegate_sql_gaps = true;
                    continue;
                }
                rule.options["unanalyzableSql"] = "ignore".into();
            }
            if let Some(policy) = &mut rule.resolved_analysis {
                policy.unanalyzable = Unanalyzable::Ignore;
            }
        }
        Ok(())
    }
}
