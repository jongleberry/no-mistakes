use super::*;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::rules::nested_controls::{check_with_files, required_files};
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::config::v2::schema::RuleDef;
use std::sync::Arc;

fn rules_fixture() -> PathBuf {
    crate::test_support::ensure_installed();
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links"),
    )
}

#[test]
fn validates_check_interactive_descendants_option() {
    let omitted: RuleDef =
        serde_yaml::from_str("rule: react-no-nested-buttons-and-links\nscope: repository").unwrap();
    validate_options(&omitted).unwrap();

    let enabled: RuleDef = serde_yaml::from_str(
        "rule: react-no-nested-buttons-and-links\nscope: repository\noptions:\n  checkInteractiveDescendants: true",
    )
    .unwrap();
    validate_options(&enabled).unwrap();

    let disabled: RuleDef = serde_yaml::from_str(
        "rule: react-no-nested-buttons-and-links\nscope: repository\noptions:\n  checkInteractiveDescendants: false",
    )
    .unwrap();
    validate_options(&disabled).unwrap();

    let bad_type: RuleDef = serde_yaml::from_str(
        "rule: react-no-nested-buttons-and-links\nscope: repository\noptions:\n  checkInteractiveDescendants: 'yes'",
    )
    .unwrap();
    let err = validate_options(&bad_type).unwrap_err().to_string();
    assert!(err.contains("checkInteractiveDescendants"), "{err}");

    let unknown: RuleDef = serde_yaml::from_str(
        "rule: react-no-nested-buttons-and-links\nscope: repository\noptions:\n  bogusOption: true",
    )
    .unwrap();
    let err = validate_options(&unknown).unwrap_err().to_string();
    assert!(err.contains("bogusOption"), "{err}");
}

#[test]
fn examples_pass_when_off_and_report_input_and_button_role_when_on() {
    let fixture = rules_fixture();
    let root = fixture.join("interactive-examples");
    let files = vec![root.join("page.tsx")];

    let off_cfg = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&fixture.join("configs/wrappers-and-defaults.yml")),
    )
    .unwrap();
    assert!(check_with_files(&root, &off_cfg, &files)
        .unwrap()
        .is_empty());

    let on_cfg = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&fixture.join("configs/interactive-descendants.yml")),
    )
    .unwrap();
    let findings = check_with_files(&root, &on_cfg, &files).unwrap();
    let lines: Vec<usize> = findings.iter().map(|f| f.line).collect();
    assert_eq!(lines, [2, 3], "{findings:?}");
    assert!(findings[0].message.contains("<input>"), "{findings:?}");
    assert!(
        findings[1].message.contains("<span role=\"button\">"),
        "{findings:?}"
    );
}

#[test]
fn two_rule_applications_with_different_option_values_stay_isolated() {
    let fixture = rules_fixture();
    let root = fixture.join("interactive-examples");
    let files = vec![root.join("page.tsx")];
    let sources = source_store_for_files(&files);
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
version: 2
rules:
  - rule: react-no-nested-buttons-and-links
    scope: repository
    options:
      checkInteractiveDescendants: false
  - rule: react-no-nested-buttons-and-links
    scope: repository
    options:
      checkInteractiveDescendants: true
"#,
    )
    .unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.clone(),
        Vec::new(),
        CheckFactPlan {
            nested_control_paths: required_files(&config, &files).unwrap(),
            ..Default::default()
        },
        None,
        Arc::clone(&sources),
    );
    let diag = diagnostics_with_graph(
        &root,
        &config,
        &files,
        (Some(&facts), None),
        &sources,
        None,
        false,
    )
    .unwrap();
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);
}

#[test]
fn interactive_spread_suppresses_child_spread_only_when_option_is_on() {
    let fixture = rules_fixture();
    let root = fixture.join("interactive");
    let files = vec![root.join("components.tsx"), root.join("page.tsx")];
    let sources = source_store_for_files(&files);

    let off_cfg = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&fixture.join("configs/wrappers-and-defaults.yml")),
    )
    .unwrap();
    let on_cfg = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&fixture.join("configs/interactive-descendants.yml")),
    )
    .unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.clone(),
        Vec::new(),
        CheckFactPlan {
            nested_control_paths: required_files(&on_cfg, &files).unwrap(),
            ..Default::default()
        },
        None,
        Arc::clone(&sources),
    );
    let off = diagnostics_with_graph(
        &root,
        &off_cfg,
        &files,
        (Some(&facts), None),
        &sources,
        None,
        false,
    )
    .unwrap();
    let on = diagnostics_with_graph(
        &root,
        &on_cfg,
        &files,
        (Some(&facts), None),
        &sources,
        None,
        false,
    )
    .unwrap();

    // `<input {...props} />` (line 116) emits ChildSpread when off,
    // and UncertainInteractive (not ChildSpread) when on.
    assert!(
        off.advisories.iter().any(|a| a.line == 116
            && a.message
                .contains("JSX spread `{...props}` may supply children")),
        "{:?}",
        off.advisories
    );
    assert!(
        on.advisories
            .iter()
            .any(|a| a.line == 116 && a.message.contains("dynamic or spread-overwritten type")),
        "{:?}",
        on.advisories
    );
    assert!(
        !on.advisories.iter().any(|a| a.line == 116
            && a.message
                .contains("JSX spread `{...props}` may supply children")),
        "{:?}",
        on.advisories
    );
    // Line 159 (`<span role="button">Edit</span>`) is suppressed by disable-next-line.
    assert!(
        !on.findings.iter().any(|f| f.line == 159),
        "{:?}",
        on.findings
    );
}
