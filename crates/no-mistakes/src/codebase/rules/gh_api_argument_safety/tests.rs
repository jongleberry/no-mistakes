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
fn recognizes_shell_extensions_and_action_manifest_errors() {
    assert!(super::is_shell_extension(std::path::Path::new(
        "scripts/a.sh"
    )));
    assert!(super::is_shell_extension(std::path::Path::new(
        "scripts/a.bash"
    )));
    assert!(!super::is_shell_extension(std::path::Path::new("src/a.ts")));
    assert!(super::is_custom_action_manifest("action.yml"));
    assert!(super::is_custom_action_manifest("actions/foo/action.yaml"));
    assert!(!super::is_custom_action_manifest("ci.yml"));

    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/gh-api-argument-safety");
    let clean_root = base.join("fixture/clean");
    let cfg_path = base.join("configs/default.yml");
    let (config, _) =
        crate::config::v2::load_v2_config_with_path(&clean_root, Some(&cfg_path)).unwrap();
    let findings =
        super::check_with_files(&clean_root, &config, &[clean_root.join("scripts/ok.sh")]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");

    let manifest_root = base.join("fixture/flags-and-manifests");
    let (m_cfg, _) =
        crate::config::v2::load_v2_config_with_path(&manifest_root, Some(&cfg_path)).unwrap();
    let unreadable = manifest_root.join("custom-actions/unreadable/action.yml");
    let unparsable = manifest_root.join("custom-actions/unparsable/action.yml");
    let clean_action = manifest_root.join("custom-actions/clean/action.yml");
    let findings =
        super::check_with_files(&manifest_root, &m_cfg, &[unreadable, unparsable, clean_action])
            .unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings
        .iter()
        .all(|f| f.target.as_deref() == Some("unanalyzable")));
}
