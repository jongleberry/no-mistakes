use super::effort::diagnostics_with_files_and_sources;
use super::*;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::schema::{RuleDef, RuleScope};
use crate::config::v2::{EffectiveRuleAnalysis, Effort, NoMistakesConfig, Unanalyzable};
use std::sync::Arc;

const WORKFLOW: &str = ".github/workflows/ci.yml";

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-download-integrity/fixture")
            .join(name),
    )
}

fn rule(effort: Effort, unanalyzable: Unanalyzable) -> RuleDef {
    RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        resolved_analysis: Some(EffectiveRuleAnalysis {
            effort,
            unanalyzable,
        }),
        ..RuleDef::default()
    }
}

#[test]
fn applications_keep_independent_max_report_and_advise_policies() {
    let root = fixture_root("fail");
    let files = vec![root.join(WORKFLOW)];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = NoMistakesConfig {
        rules: vec![
            rule(Effort::Low, Unanalyzable::Report),
            rule(Effort::Low, Unanalyzable::Advise),
            rule(Effort::Max, Unanalyzable::Ignore),
        ],
        ..NoMistakesConfig::default()
    };
    let result = diagnostics_with_files_and_sources(
        &root,
        &config,
        &files,
        &sources,
        &crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files),
        true,
    )
    .unwrap();
    assert_eq!(result.advisories.len(), 5);
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|finding| finding.message.contains("unanalyzable at effort low"))
            .count(),
        5
    );
    assert!(result.findings.iter().any(|finding| finding
        .message
        .contains("downloads `https://example.invalid/b.tgz`")));
}

#[test]
fn shared_analysis_options_are_sanitized_but_unknown_rule_options_still_fail() {
    let root = fixture_root("fail");
    let files = vec![root.join(WORKFLOW)];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let mut application = rule(Effort::Low, Unanalyzable::Advise);
    application.options = serde_yaml::from_str("effort: low\nunanalyzable: advise\n").unwrap();
    let mut config = NoMistakesConfig {
        rules: vec![application],
        ..NoMistakesConfig::default()
    };
    let result = diagnostics_with_files_and_sources(
        &root,
        &config,
        &files,
        &sources,
        &crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files),
        true,
    )
    .unwrap();
    assert_eq!(result.advisories.len(), 5);
    config.rules[0].options = serde_yaml::from_str("unexpected: true\n").unwrap();
    let error = diagnostics_with_files_and_sources(
        &root,
        &config,
        &files,
        &sources,
        &crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files),
        true,
    )
    .err()
    .unwrap();
    assert!(error.to_string().contains("invalid options"), "{error}");
}

mod boundary;
