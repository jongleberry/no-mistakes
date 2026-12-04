use super::{ConfigAnchor, DisableDirectivePolicy, NoMistakesConfig, Path, RuleDef};
use std::collections::BTreeSet;

pub(super) fn profile(file: &str, rule: &RuleDef) -> String {
    // The allowance can disappear while the application and its scope stay active.
    let descriptor = serde_json::to_string(&(
        file,
        &rule.rule,
        &rule.name,
        &rule.scope,
        &rule.projects,
        &rule.tests,
        &rule.include,
        &rule.exclude,
    ))
    .expect("rule application scope serializes");
    format!(
        "allow-audit:{}",
        crate::check_ratchet::fingerprint([descriptor])
    )
}

pub(crate) fn baseline_profiles(root: &Path, config: &NoMistakesConfig) -> BTreeSet<String> {
    config
        .rules
        .iter()
        .filter(|rule| {
            rule.enabled
                && config.rule_has_effective_target(rule)
                && config.effective_unused_allow_policy(rule) == DisableDirectivePolicy::Advise
        })
        .map(|rule| profile(ConfigAnchor::resolve(root, config, None, rule).file(), rule))
        .collect()
}
