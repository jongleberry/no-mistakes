use crate::codebase::rules::{source_store_for_files, RuleFinding};
use crate::config::v2::{
    schema::{Project, RuleDef, RuleScope},
    NoMistakesConfig,
};
use crate::registration::quality::markdown::scope::markdown_files;
use crate::registration::quality::markdown::structure_budget::check_with_files_sources_and_facts;
use anyhow::Result;
use no_mistakes_rules_quality::markdown_facts::{MarkdownFactMap, MarkdownFactPlan};
use no_mistakes_rules_quality::markdown_structure_budget::RULE_ID;
use std::path::{Path, PathBuf};

fn config(options: &str, include: &[&str], exclude: &[&str]) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            include: include.iter().map(|item| (*item).to_string()).collect(),
            exclude: exclude.iter().map(|item| (*item).to_string()).collect(),
            options: serde_yaml::from_str(options).unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/no-mistakes-rules-quality/fixtures/rules/markdown-structure-budget")
        .join(name)
}

fn run(
    root: &Path,
    config: &NoMistakesConfig,
    relative_files: &[&str],
) -> Result<Vec<RuleFinding>> {
    let files = relative_files
        .iter()
        .map(|file| root.join(file))
        .collect::<Vec<_>>();
    let sources = source_store_for_files(&files);
    let mut plan = MarkdownFactPlan::default();
    plan.request_pulldown(markdown_files(&files));
    let facts = MarkdownFactMap::prepare(&plan, &sources);
    check_with_files_sources_and_facts(root, config, &files, &facts, &sources)
}

#[test]
fn rejects_duplicate_baseline_keys_across_external_project_roots() {
    let root = fixture("external-request");
    let mut config = config("", &[], &[]);
    for name in ["external-one", "external-two"] {
        config.projects.insert(
            name.to_string(),
            Project {
                root: Some(
                    root.parent()
                        .unwrap()
                        .join(name)
                        .to_string_lossy()
                        .to_string(),
                ),
                ..Default::default()
            },
        );
    }
    config.rules[0].scope = None;
    config.rules[0].projects = vec!["external-one".to_string(), "external-two".to_string()];
    let error = run(
        &root,
        &config,
        &["../external-one/CLAUDE.md", "../external-two/CLAUDE.md"],
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("ambiguous baseline key `CLAUDE.md`"));
}

#[test]
fn baseline_requires_tracked_valid_json() {
    let root = fixture("invalid-baseline");
    let config = config("baselineFile: baseline.json", &["**/*.md"], &[]);
    assert!(run(&root, &config, &["doc.md", "baseline.json"]).is_err());
    assert!(run(&root, &config, &["doc.md"])
        .unwrap_err()
        .to_string()
        .contains("tracked"));
}

#[test]
fn rejects_ambiguous_stale_external_baseline_keys() {
    let root = fixture("external-request");
    let mut config = config("baselineFile: baseline.json", &[], &[]);
    for name in ["external-one", "external-two"] {
        config.projects.insert(
            name.to_string(),
            Project {
                root: Some(
                    root.parent()
                        .unwrap()
                        .join(name)
                        .to_string_lossy()
                        .to_string(),
                ),
                ..Default::default()
            },
        );
    }
    config.rules[0].scope = None;
    config.rules[0].projects = vec!["external-one".to_string(), "external-two".to_string()];
    let error = run(
        &root,
        &config,
        &[
            "baseline.json",
            "../external-one/one.md",
            "../external-two/two.md",
        ],
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("ambiguous baseline key `stale.md`"));
}

#[test]
fn reports_read_failures_instead_of_a_stale_deleted_baseline() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/markdown-read-failure");
    let error = run(
        &root,
        &config(
            "maxLines: 1\nbaselineFile: baseline.json",
            &["**/*.md"],
            &[],
        ),
        &["unreadable.md", "baseline.json"],
    )
    .unwrap_err();
    assert!(error.to_string().contains(RULE_ID));
    assert!(error.to_string().contains("could not read Markdown file"));
}

#[test]
fn rejects_invalid_options_globs_and_unreadable_baseline() {
    let root = fixture("invalid-baseline");
    assert!(run(&root, &config("maxLines: bad", &[], &[]), &["doc.md"]).is_err());
    assert!(run(&root, &config("", &["["], &[]), &["doc.md"]).is_err());
    assert!(run(
        &root,
        &config("baselineFile: missing.json", &["**/*.md"], &[]),
        &["doc.md", "missing.json"],
    )
    .is_err());
}
