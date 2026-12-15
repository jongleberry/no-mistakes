use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::config::v2::NoMistakesConfig;

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    super::needs_deep_analysis(config).then(|| {
        let identifier_provenance = needs_identifier_provenance(config);
        GraphBuildPlan {
            calls: true,
            imports: true,
            effect_selectors: needs_module_validators(config),
            value_import_selectors: identifier_provenance,
            identifier_provenance,
            ..GraphBuildPlan::default()
        }
    })
}

fn needs_identifier_provenance(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-no-unbounded-sql-identifier")
        .iter()
        .any(|rule| {
            config
                .effective_rule_analysis(rule)
                .is_ok_and(|policy| policy.effort == crate::config::v2::Effort::Max)
        })
}

fn needs_module_validators(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-no-unbounded-sql-identifier")
        .iter()
        .any(|rule| {
            config.effective_rule_analysis(rule).map_or(true, |policy| {
                policy.effort == crate::config::v2::Effort::Max
            }) && ["identifierValidators", "identifierSources"]
                .iter()
                .any(|key| {
                    rule.options
                        .get(*key)
                        .and_then(serde_yaml::Value::as_sequence)
                        .is_some_and(|validators| {
                            validators.iter().any(|validator| {
                                validator
                                    .get("module")
                                    .and_then(serde_yaml::Value::as_str)
                                    .is_some_and(|module| !module.is_empty())
                            })
                        })
                })
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
