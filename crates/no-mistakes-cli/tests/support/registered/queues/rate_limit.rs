use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::queue_rate_limit_error_delay::RULE_ID;
use crate::config::v2::schema::NoMistakesConfig;
use no_mistakes_register_ops::queues::rate_limit::{check_with_catalog, RULE};
use std::path::{Path, PathBuf};

fn config_messages(config: &NoMistakesConfig) -> Vec<String> {
    let mut errors = Vec::new();
    for rule in config
        .rules
        .iter()
        .filter(|r| r.enabled && r.rule == RULE_ID)
    {
        if let Err(error) = config.effective_rule_analysis(rule) {
            errors.push(error.to_string());
        }
        match (RULE.validate)(rule) {
            Ok(found) => errors.extend(found),
            Err(error) => errors.push(format!("{error:#}")),
        }
    }
    errors
}

#[test]
fn collect_config_errors_reports_unknown_fields_and_invalid_analysis_policy() {
    let bad_yaml = "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      unanalyzable: bogus\n      unknownField: true\n      targets: []\n";
    let config: NoMistakesConfig = serde_yaml::from_str(bad_yaml).unwrap();
    assert!(!config_messages(&config).is_empty());

    let valid_yaml = "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n";
    let valid_config: NoMistakesConfig = serde_yaml::from_str(valid_yaml).unwrap();
    let ok_errors = config_messages(&valid_config);
    assert!(ok_errors.is_empty(), "{ok_errors:?}");
}

#[test]
fn check_with_catalog_entry_guards_and_broken_parse_are_covered() {
    let empty_cfg = NoMistakesConfig::default();
    let empty_res = check_with_catalog(
        Path::new("/repo"),
        &empty_cfg,
        None,
        &CheckFactMap::default(),
        None,
    )
    .unwrap();
    assert!(empty_res.findings.is_empty());

    for yaml in [
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      unanalyzable: bogus\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      unknownField: 1\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      targets: []\n",
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
    ] {
        let cfg: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(check_with_catalog(Path::new("/repo"), &cfg, None, &CheckFactMap::default(), None).is_err());
    }

    let broken_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-rate-limit-error-delay/broken-parse");
    let findings = crate::codebase::rules::run_check(&broken_root, None, None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "broken.ts");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}
