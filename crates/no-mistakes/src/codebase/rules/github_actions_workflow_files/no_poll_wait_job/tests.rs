use no_mistakes_rule_kernel::finding::RuleFinding;

fn fixture(name: &str, config: &str) -> Result<Vec<RuleFinding>, anyhow::Error> {
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-no-poll-wait-job");
    let root = crate::codebase::ts_resolver::normalize_path(&base.join("fixture").join(name));
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(base.join("configs").join(config)).unwrap())
            .unwrap();
    let names: &[&str] = match name {
        "report" => &[
            ".github/actions/wait/action.yml",
            ".github/workflows/wait.yml",
        ],
        "pass" => &[".github/workflows/pass.yml"],
        _ => &[".github/workflows/retry.yml"],
    };
    let files: Vec<_> = names.iter().map(|file| root.join(file)).collect();
    super::check_with_files(&root, &config, &files)
}

#[test]
fn saved_fixtures_report_only_configured_waiting_loops() {
    assert_eq!(fixture("report", "report.yml").unwrap().len(), 4);
    assert!(fixture("pass", "report.yml").unwrap().is_empty());
    assert!(fixture("report", "unconfigured.yml").unwrap().is_empty());
    assert_eq!(fixture("bounded", "report.yml").unwrap().len(), 1);
    assert!(fixture("bounded", "bounded.yml").unwrap().is_empty());
}

#[test]
fn blank_poll_commands_are_configuration_errors() {
    let mut config = crate::config::v2::NoMistakesConfig::default();
    config.rules.push(crate::config::v2::schema::RuleDef {
        rule: super::RULE_ID.to_string(),
        scope: Some(crate::config::v2::schema::RuleScope::Repository),
        options: serde_yaml::from_str("pollCommands: ['  ']").unwrap(),
        ..Default::default()
    });
    let error = super::check_with_files(std::path::Path::new("."), &config, &[]).unwrap_err();
    assert!(error.to_string().contains("must name a command"), "{error}");
}

#[test]
fn empty_poll_commands_still_diagnose_invalid_selected_yaml() {
    use crate::config::v2::{NoMistakesConfig, Unanalyzable};

    let root = crate::codebase::ts_resolver::normalize_path(
        &crate::test_support::rule_fixture_root("github-actions-invalid-yaml"),
    );
    let config_path = crate::test_support::rule_fixture_root(super::RULE_ID)
        .parent()
        .unwrap()
        .join("configs/unconfigured.yml");
    let mut config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    config.rules[0].options = serde_yaml::from_str("pollCommands: []").unwrap();
    let files = ["broken.yml", "control.yml"].map(|name| root.join(".github/workflows").join(name));
    let sources = crate::codebase::rules::source_store_for_files(&files);
    for (policy, findings, advisories) in
        [(Unanalyzable::Report, 1, 0), (Unanalyzable::Advise, 0, 1)]
    {
        config.unanalyzable = Some(policy);
        let output =
            super::diagnostics_with_files_and_sources(&root, &config, &files, &sources, false)
                .unwrap();
        assert_eq!(
            (output.findings.len(), output.advisories.len()),
            (findings, advisories)
        );
        for row in output.findings.iter().chain(&output.advisories) {
            assert_eq!(row.file, ".github/workflows/broken.yml");
            assert_eq!((row.line, row.target.as_deref()), (3, Some("unanalyzable")));
        }
    }
}
