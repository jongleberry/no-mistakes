use crate::v2::load_v2_config_with;
use crate::v2::schema::SwiftConfig;
use std::path::{Path, PathBuf};

fn load_v2_config(root: &Path, cli: Option<&Path>) -> anyhow::Result<crate::v2::NoMistakesConfig> {
    load_v2_config_with(root, cli, |dir| vec![dir.join(".no-mistakes.yml")])
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2")
        .join(name)
        .join("fixture")
}

#[test]
fn declared_package_argv_is_kept_literal() {
    let cfg = load_v2_config(&fixture("swift-base-commands"), None).unwrap();
    assert_eq!(
        cfg.tests
            .swift
            .base_commands
            .get("clients/android")
            .unwrap(),
        &vec!["host's swift".to_string(), "test".to_string()]
    );
    assert!(!cfg.tests.swift.base_commands.contains_key("clients/core"));
}

#[test]
fn unknown_package_names_the_declared_list() {
    let err = load_v2_config(&fixture("swift-base-commands-unknown"), None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("tests.swift.baseCommands.clients/missing"));
    assert!(err.contains("declared tests.swift.packages"));
}

#[test]
fn empty_argv_names_the_fix() {
    let err = load_v2_config(&fixture("swift-base-commands-empty"), None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("non-empty argv"));
    assert!(err.contains("[swift, test]"));
}

#[test]
fn blank_argument_rejects_shell_splitting() {
    let err = load_v2_config(&fixture("swift-base-commands-blank"), None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("baseCommands.clients/android[1]"));
    assert!(err.contains("literal argument"));
}

#[test]
fn trailing_slash_duplicate_is_one_package() {
    let err = load_v2_config(&fixture("swift-base-commands-duplicate"), None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("clients/android"));
    assert!(err.contains("more than once"));
}

#[test]
fn whitespace_only_argument_is_blank() {
    let err = load_v2_config(&fixture("swift-base-commands-whitespace"), None)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("baseCommands.swift-clients/android[0]"),
        "{err}"
    );
    assert!(err.contains("literal argument"), "{err}");
}

#[test]
fn misspelled_base_commands_key_is_rejected() {
    let err = load_v2_config(&fixture("swift-base-commands-typo"), None).unwrap_err();
    // CLI prints the anyhow chain (`{error:#}`), which carries the serde cause.
    let err = format!("{err:#}");
    assert!(err.contains("unknown field"), "{err}");
    assert!(err.contains("baseCommands"), "{err}");
}

#[test]
fn base_command_for_prefers_exact_key_then_trimmed_key() {
    let mut cfg = SwiftConfig::default();
    cfg.base_commands.insert(
        "clients/android/".to_string(),
        vec!["host".to_string(), "test".to_string()],
    );
    let expected = ["host".to_string(), "test".to_string()];
    assert_eq!(
        cfg.base_command_for("clients/android/"),
        Some(expected.as_slice())
    );
    assert_eq!(
        cfg.base_command_for("clients/android"),
        Some(expected.as_slice())
    );
    assert_eq!(cfg.base_command_for("clients/core"), None);
}

#[test]
fn validate_matches_and_deduplicates_backslash_and_slash_package_keys() {
    let mut swift = SwiftConfig {
        packages: vec![r"swift-clients\core".to_string()],
        ..Default::default()
    };
    swift.base_commands.insert(
        "swift-clients/core".to_string(),
        vec!["custom-swift".to_string(), "test".to_string()],
    );
    super::validate(&swift).unwrap();

    swift.base_commands.insert(
        r"swift-clients\core\".to_string(),
        vec!["other-swift".to_string(), "test".to_string()],
    );
    let err = super::validate(&swift).unwrap_err().to_string();
    assert!(err.contains("swift-clients/core"), "{err}");
    assert!(err.contains("more than once"), "{err}");
}

#[test]
fn validate_accepts_xcode_containers_and_base_commands_and_rejects_invalid_suffixes() {
    use super::super::super::schema::{XcodeConfig, XcodeContainerConfig};
    let mut swift = SwiftConfig {
        xcode: XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/Acme.xcodeproj".to_string(),
                scheme: Some("Acme".to_string()),
                test_plan: Some("ios/Acme.xctestplan".to_string()),
            }],
            workspaces: vec![XcodeContainerConfig {
                path: "ios/Acme.xcworkspace".to_string(),
                scheme: Some("Acme".to_string()),
                test_plan: None,
            }],
            test_plans: vec!["ios/Acme.xctestplan".to_string()],
        },
        ..Default::default()
    };
    swift.base_commands.insert(
        "ios/Acme.xcodeproj".to_string(),
        vec!["xcodebuild".to_string(), "test".to_string()],
    );
    super::validate(&swift).unwrap();

    swift.xcode.projects[0].path = "ios/NotAProject".to_string();
    let err = super::validate(&swift).unwrap_err().to_string();
    assert!(err.contains(".xcodeproj"), "{err}");

    swift.xcode.projects[0].path = "ios/Acme.xcodeproj".to_string();
    swift.xcode.test_plans = vec!["ios/NotAPlan.json".to_string()];
    let err = super::validate(&swift).unwrap_err().to_string();
    assert!(err.contains(".xctestplan"), "{err}");
}

#[test]
fn toolchain_version_config_accepts_valid_and_rejects_invalid_values() {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-versioned-manifests");
    let cfg = load_v2_config(
        &fixture_root.join("fixture"),
        Some(&fixture_root.join("configs/swift-6-0.yml")),
    )
    .unwrap();
    assert_eq!(cfg.tests.swift.toolchain_version.as_deref(), Some("6.0"));

    let err = load_v2_config(
        &fixture_root.join("fixture"),
        Some(&fixture_root.join("configs/invalid-toolchain.yml")),
    )
    .unwrap_err();
    assert!(
        format!("{err:#}").contains("tests.swift.toolchainVersion"),
        "{err:#}"
    );
}
