use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

// Output cases moved to the cli_pkgcfg_snapshot modules.

fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, files, sources, defer_suppression)
        .map(|output| output.findings)
}

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    core_rules::check_with_borrowed_source_store(
        root,
        config,
        all_files,
        |root, config, all_files, sources| {
            diagnostics_with_files_and_sources(root, config, all_files, sources, false)
                .map(|output| output.findings)
        },
    )
}

const OPTIONS: &str = r#"
sourceFile: .mise.toml
sourceKey: tools.aqua:lycheeverse/lychee
anchors:
  - file: .github/actions/setup-lychee/action.yml
    pattern: 'LYCHEE_VERSION:\s*(\d+\.\d+\.\d+)'
    label: lychee
"#;

const PAIR: [&str; 2] = [".mise.toml", ".github/actions/setup-lychee/action.yml"];

fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/version-pin-consistency/fixture")
            .join(name),
    )
}

fn config(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(yaml).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn run(root: &Path, yaml: &str, files: &[&str]) -> Vec<RuleFinding> {
    let files: Vec<PathBuf> = files.iter().map(|file| root.join(file)).collect();
    check_with_files(root, &config(yaml), &files).unwrap()
}

#[test]
fn skip_when_configured_files_are_not_tracked() {
    let findings = run(&fixture("pass"), OPTIONS, &["README.md"]);
    assert!(findings.is_empty(), "{findings:?}");
}

mod extra;
mod guard;
mod key_line;

mod unavailable_source;
