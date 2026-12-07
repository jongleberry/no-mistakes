use super::{check, check_with_files, diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::ts_source::discover_files;
use crate::config::v2::{load_v2_config, NoMistakesConfig};
use std::path::PathBuf;

fn rule_dir() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules")
            .join(RULE_ID),
    )
}

#[test]
fn standalone_and_diagnostics_entrypoints_match_saved_fixtures() {
    let base = rule_dir();
    let config_path = base.join("configs/policy.yml");
    let reported_root = base.join("fixture/reported");
    let config: NoMistakesConfig = load_v2_config(&reported_root, Some(&config_path)).unwrap();
    let findings = check(&reported_root, &config).unwrap();
    assert_eq!(findings.len(), 7);
    let files = discover_files(&reported_root, &config.filesystem.skip_directories);
    assert_eq!(check_with_files(&reported_root, &config, &files).unwrap(), findings);

    let unparsable_root = base.join("fixture/unparsable");
    let unparsable_files = discover_files(&unparsable_root, &config.filesystem.skip_directories);
    let sources = crate::codebase::rules::source_store_for_files(&unparsable_files);
    let diag = diagnostics_with_files_and_sources(
        &unparsable_root,
        &config,
        &unparsable_files,
        &sources,
        false,
    )
    .unwrap();
    assert!(diag.findings.is_empty());
    assert_eq!(diag.advisories.len(), 8);
}

#[test]
fn validates_shell_files_and_collects_config_errors_and_include_filters() {
    let base = rule_dir();
    let root = base.join("fixture/shell-scripts");
    let err = load_v2_config(&root, Some(&base.join("configs/invalid-shell-glob.yml"))).unwrap_err();
    assert!(format!("{err:#}").contains("options.shellFiles"), "{err:#}");

    let policy_cfg = base.join("configs/policy-shell.yml");
    let mut valid_config = load_v2_config(&root, Some(&policy_cfg)).unwrap();
    let mut unknown_config = valid_config.clone();
    unknown_config.rules[0].options["unknownField"] = serde_yaml::Value::Bool(true);
    let err = crate::codebase::rules::validate_options::validate_rule_options(
        &root,
        &policy_cfg,
        &unknown_config,
        &|_| None,
    )
    .unwrap_err();
    assert!(format!("{err:#}").contains("unknownField"), "{err:#}");

    let mut files = discover_files(&root, &valid_config.filesystem.skip_directories);
    files.push(root.join("scripts/missing.sh"));
    let sources = crate::codebase::rules::source_store_for_files(&files);
    valid_config.rules[0].options["shellFiles"] = serde_yaml::Value::Sequence(vec![
        serde_yaml::Value::String("scripts/**/*.sh".into()),
        serde_yaml::Value::String(".github/workflows/*.yml".into()),
    ]);
    let diag =
        diagnostics_with_files_and_sources(&root, &valid_config, &files, &sources, false).unwrap();
    assert!(!diag.findings.is_empty() && !diag.advisories.is_empty());

    let reported_root = base.join("fixture/reported");
    let mut config = load_v2_config(&reported_root, Some(&base.join("configs/policy.yml"))).unwrap();
    config.unanalyzable = Some(crate::config::v2::Unanalyzable::Ignore);
    let mut reported_files = discover_files(&reported_root, &config.filesystem.skip_directories);
    reported_files.push(reported_root.join("README.md"));
    reported_files.push(reported_root.join(".github/workflows/missing.yml"));
    let reported_sources = crate::codebase::rules::source_store_for_files(&reported_files);
    let all = diagnostics_with_files_and_sources(
        &reported_root,
        &config,
        &reported_files,
        &reported_sources,
        true,
    )
    .unwrap();
    assert_eq!(all.findings.len(), 7);
    config.rules[0].options["include"] =
        serde_yaml::Value::Sequence(vec![serde_yaml::Value::String(".github/actions/**".into())]);
    let filtered = diagnostics_with_files_and_sources(
        &reported_root,
        &config,
        &reported_files,
        &reported_sources,
        true,
    )
    .unwrap();
    assert_eq!(filtered.findings.len(), 1);
    assert_eq!(filtered.findings[0].file, ".github/actions/release/action.yml");

    let mut cfg = NoMistakesConfig::default();
    cfg.rules.clear();
    crate::codebase::rules::validate_options::validate_rule_options(
        std::path::Path::new("."),
        std::path::Path::new(".no-mistakes.yml"),
        &cfg,
        &|_| None,
    )
    .unwrap();
}
