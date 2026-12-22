use super::{validate_options, Options, RULE_ID};

#[test]
fn validates_gh_api_argument_safety_options() {
    assert_eq!(RULE_ID, "gh-api-argument-safety");
    assert!(validate_options(&Options::default()).is_ok());
    assert!(validate_options(&Options {
        method_message: Some("Pass -X GET explicitly.".to_owned()),
        shell_quoting_message: Some("Quote the endpoint path.".to_owned()),
    })
    .is_ok());
    assert!(validate_options(&Options {
        method_message: Some("   ".to_owned()),
        shell_quoting_message: None,
    })
    .is_err());
    assert!(validate_options(&Options {
        method_message: None,
        shell_quoting_message: Some("".to_owned()),
    })
    .is_err());
}

#[test]
fn recognizes_shell_extensions_and_custom_action_manifests() {
    assert!(super::is_shell_extension(std::path::Path::new("scripts/a.sh")));
    assert!(super::is_shell_extension(std::path::Path::new("scripts/a.bash")));
    assert!(!super::is_shell_extension(std::path::Path::new("src/a.ts")));
    assert!(super::is_custom_action_manifest("action.yml"));
    assert!(super::is_custom_action_manifest("actions/foo/action.yaml"));
    assert!(!super::is_custom_action_manifest("ci.yml"));
    assert!(super::has_action_runs_using("runs:\n  using: composite\n"));
    assert!(!super::has_action_runs_using("name: plain\n"));

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/gh-api-argument-safety/fixture/clean");
    let cfg_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/gh-api-argument-safety/configs/default.yml");
    let (config, _) = crate::config::v2::load_v2_config_with_path(&root, Some(&cfg_path)).unwrap();
    let files = vec![root.join("scripts/ok.sh")];
    let findings = super::check_with_files(&root, &config, &files).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}
