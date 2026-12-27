use super::*;

const REGISTRY: &str =
    include_str!("../../../../../../packages/eslint-plugin-no-mistakes/src/index.js");

#[test]
fn the_list_matches_the_plugin_registry() {
    let mut registered: Vec<_> = REGISTRY
        .lines()
        .filter_map(|line| {
            let (name, module) = line.trim().split_once(": require(\"./rules/")?;
            assert!(module.starts_with(name.trim_matches('"')), "{line}");
            Some(name.trim_matches('"'))
        })
        .collect();
    registered.sort_unstable();
    assert_eq!(
        ESLINT_PLUGIN_RULE_IDS, registered,
        "update ESLINT_PLUGIN_RULE_IDS when the plugin gains or loses a rule"
    );
}

#[test]
fn new_plugin_names_require_the_namespace() {
    for name in [
        "vitest-timeout-cap",
        "no-mistakes/vitest-timeout-cap",
        "no-mistakes/future-plugin-rule",
        "vitest-timeout-cap,",
        "vitest-timeout-cap,no-eager-promise-fanout",
    ] {
        assert!(is_eslint_plugin_rule(name), "{name}");
    }
    for name in [
        "vitest-timeout-caps",
        "other/vitest-timeout-cap",
        "complexity",
        "future-plugin-rule",
        "no-mistakes/complexity",
        "no-mistakes/",
        "no-mistakes/other/rule",
        "",
    ] {
        assert!(!is_eslint_plugin_rule(name), "{name}");
    }
}
