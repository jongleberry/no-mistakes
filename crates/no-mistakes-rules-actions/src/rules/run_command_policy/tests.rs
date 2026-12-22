use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::*;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;

fn rule_dir() -> PathBuf {
    no_mistakes_rule_kernel::paths::normalize_path(rule_fixture_root(RULE_ID).parent().unwrap())
}

fn load_test_config(path: &Path) -> TestConfig {
    serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn standalone_and_diagnostics_entrypoints_match_saved_fixtures() {
    let base = rule_dir();
    let config = load_test_config(&base.join("configs/policy.yml"));
    let reported_root = base.join("fixture/reported");
    let files = discover_yaml_and_files(&reported_root);
    let host = TestActionsHost::new(&reported_root, &config);
    let findings = diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings;
    assert_eq!(findings.len(), 7);

    let unparsable_root = base.join("fixture/unparsable");
    let unparsable_files = discover_yaml_and_files(&unparsable_root);
    let host = TestActionsHost::new(&unparsable_root, &config);
    let diag = diagnostics_with_files_and_sources(&host, &unparsable_files, false).unwrap();
    assert!(diag.findings.is_empty());
    assert_eq!(diag.advisories.len(), 8);
}

#[test]
fn validates_shell_files_and_include_filters() {
    let base = rule_dir();
    let root = base.join("fixture/shell-scripts");
    let invalid = load_test_config(&base.join("configs/invalid-shell-glob.yml"));
    let opts: Options = invalid.rules[0].try_rule_options().unwrap();
    let Err(err) = options::compile(opts) else {
        panic!("expected invalid shell glob error");
    };
    assert!(format!("{err:#}").contains("options.shellFiles"), "{err:#}");

    let mut valid_config = load_test_config(&base.join("configs/policy-shell.yml"));
    let mut unknown_config = valid_config.clone();
    unknown_config.rules[0].options["unknownField"] = serde_yaml::Value::Bool(true);
    let err = unknown_config.rules[0]
        .try_rule_options::<Options>()
        .unwrap_err();
    assert!(format!("{err:#}").contains("unknownField"), "{err:#}");

    let mut files = discover_yaml_and_files(&root);
    files.push(root.join("scripts/missing.sh"));
    valid_config.rules[0].options["shellFiles"] = serde_yaml::Value::Sequence(vec![
        serde_yaml::Value::String("scripts/**/*.sh".into()),
        serde_yaml::Value::String(".github/workflows/*.yml".into()),
    ]);
    let host = TestActionsHost::new(&root, &valid_config);
    let diag = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert!(!diag.findings.is_empty() && !diag.advisories.is_empty());

    let reported_root = base.join("fixture/reported");
    let mut config = load_test_config(&base.join("configs/policy.yml"));
    config.unanalyzable = Some(Unanalyzable::Ignore);
    let mut reported_files = discover_yaml_and_files(&reported_root);
    reported_files.push(reported_root.join("README.md"));
    reported_files.push(reported_root.join(".github/workflows/missing.yml"));
    let host = TestActionsHost::new(&reported_root, &config);
    let all = diagnostics_with_files_and_sources(&host, &reported_files, true).unwrap();
    assert_eq!(all.findings.len(), 7);
    config.rules[0].options["include"] =
        serde_yaml::Value::Sequence(vec![serde_yaml::Value::String(".github/actions/**".into())]);
    let host = TestActionsHost::new(&reported_root, &config);
    let filtered = diagnostics_with_files_and_sources(&host, &reported_files, true).unwrap();
    assert_eq!(filtered.findings.len(), 1);
    assert_eq!(
        filtered.findings[0].file,
        ".github/actions/release/action.yml"
    );
}

#[test]
fn ignoring_unknown_bash_operands_still_checks_executable_commands() {
    let root = rule_dir().join("fixture/bash-operands");
    let mut config = load_test_config(&root.join(".no-mistakes.yml"));
    config.unanalyzable = Some(Unanalyzable::Ignore);
    for root in [root, rule_dir().join("fixture/bash-expressions")] {
        let host = TestActionsHost::new(&root, &config);
        let files = discover_yaml_and_files(&root);
        let diag = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
        assert!(diag.advisories.is_empty());
        assert_eq!(diag.findings.len(), 12, "{}", root.display());
    }
}
