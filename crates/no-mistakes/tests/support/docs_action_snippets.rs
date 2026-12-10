use super::{docs_rule_snippets, repo_root};

#[test]
fn composite_action_doc_snippets_materialize_under_github_actions() {
    let pages = docs_rule_snippets::RulePages::load(&repo_root());
    for rule in [
        "github-actions-download-integrity",
        "github-actions-script-expressions",
    ] {
        let page = docs_rule_snippets::load_page(&pages, rule);
        let valid = docs_rule_snippets::heading_section(&page.body, "Valid example");
        let composite = docs_rule_snippets::fences(&valid)
            .into_iter()
            .find(|(lang, code)| lang == "yaml" && code.contains("using: composite"))
            .unwrap_or_else(|| panic!("{rule}: composite valid example required"));
        let config = docs_rule_snippets::rule_config_yaml(&page.body, rule);
        let fixture = docs_rule_snippets::materialize_snippet(&config, &[composite]);
        let action = fixture.path().join(".github/actions/example/action.yml");
        assert!(action.exists(), "{rule}: composite action missing");
        assert!(!fixture.path().join("config.yml").exists(), "{rule}");
        let findings = docs_rule_snippets::run_rule(fixture.path(), rule).unwrap();
        assert!(findings.is_empty(), "{rule}: {findings:?}");
    }
}

#[test]
fn composite_action_yaml_is_not_wrapped_as_a_workflow() {
    let fixture = docs_rule_snippets::materialize_snippet(
        "rules:\n  - rule: github-actions-composite-step-schema\n    scope: repository\n",
        &[(
            "yaml".into(),
            "# actions/timeout/action.yml\nname: Timeout Action\nruns:\n  using: composite\n  steps:\n    - run: echo hello\n      shell: bash\n      timeout-minutes: 5\n"
                .into(),
        )],
    );
    let body = std::fs::read_to_string(fixture.path().join("actions/timeout/action.yml")).unwrap();
    assert!(
        body.contains("using: composite"),
        "composite metadata must stay an action file: {body}"
    );
    assert!(
        !body.contains("jobs:"),
        "timeout-minutes on a composite step must not wrap the file as a workflow: {body}"
    );
}
