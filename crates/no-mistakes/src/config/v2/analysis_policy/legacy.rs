use super::{sql_policy_rule, validate_low_alias, NoMistakesConfig, Unanalyzable};
use anyhow::Result;

pub fn default_unanalyzable(rule: &str) -> Unanalyzable {
    if rule == crate::codebase::rules::NO_CROSS_PACKAGE_RELATIVE_IMPORTS
        || crate::codebase::rules::cross_module::RULES.contains(&rule)
    {
        Unanalyzable::Advise
    } else {
        Unanalyzable::Report
    }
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
                if let Some(map) = rule.options.as_mapping_mut() {
                    map.remove("unanalyzable");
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
