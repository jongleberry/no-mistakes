use crate::{codebase, config, test_support};
use codebase::rules::filesystem_dispatch::{
    run_filesystem_rules_with_config,
    run_filesystem_rules_with_config_snapshot_catalog_and_sources, run_filesystem_rules_with_files,
    run_filesystem_rules_with_visible_and_snapshot, PreparedFilesystemRuleInputs,
};
use codebase::rules::{
    MARKDOWN_MERMAID_VALIDATION, MARKDOWN_REACHABILITY, MARKDOWN_STRUCTURE_BUDGET,
};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn visible_snapshot_entrypoint_excludes_untracked_markdown() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/filesystem-dispatch/markdown-visible-tracked");
    let fixture = test_support::materialize_saved_fixture(&source);
    test_support::git_init(fixture.path());
    test_support::git_add_all(fixture.path());
    let output = std::process::Command::new("git")
        .current_dir(fixture.path())
        .args(["rm", "--cached", "--", "untracked.md"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let snapshot = codebase::ts_source::VisiblePathSnapshot::new(fixture.path());
    let findings = run_filesystem_rules_with_visible_and_snapshot(
        fixture.path(),
        Some(&fixture.path().join(".no-mistakes.yml")),
        &[
            fixture.path().join("CLAUDE.md"),
            fixture.path().join("tracked.md"),
            fixture.path().join("untracked.md"),
        ],
        &snapshot,
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn dispatcher_uses_scoped_baseline_inventory_for_markdown_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/filesystem-dispatch/markdown-rules/fixture");
    let root = codebase::ts_resolver::normalize_path(&root);
    let files = [
        "docs/CLAUDE.md",
        "docs/tracked.md",
        "docs/over-budget.md",
        "baselines/reachability.json",
        "baselines/structure.json",
    ]
    .map(|file| root.join(file));
    let findings =
        run_filesystem_rules_with_files(&root, Some(&root.join(".no-mistakes.yml")), &files)
            .unwrap();

    assert!(
        findings.is_empty(),
        "tracked baselines outside the scoped docs project must remain available: {findings:#?}"
    );
}

#[test]
fn enabling_mermaid_validation_preserves_existing_markdown_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/filesystem-dispatch/markdown-rules/fixture");
    let root = codebase::ts_resolver::normalize_path(&root);
    let config_path = root.join(".no-mistakes.yml");
    let baseline = config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let mut additive = baseline.clone();
    additive.rules.push(config::v2::schema::RuleDef {
        rule: MARKDOWN_MERMAID_VALIDATION.to_string(),
        scope: Some(config::v2::schema::RuleScope::Repository),
        ..Default::default()
    });
    let files = [
        "docs/CLAUDE.md",
        "docs/tracked.md",
        "docs/over-budget.md",
        "baselines/reachability.json",
        "baselines/structure.json",
    ]
    .map(|file| root.join(file));
    let snapshot = codebase::ts_source::VisiblePathSnapshot::new(&root);
    let run = |config| {
        run_filesystem_rules_with_config_snapshot_catalog_and_sources(
            &root,
            config,
            &files,
            PreparedFilesystemRuleInputs {
                dependency_graph: None,
                session: None,
                snapshot: &snapshot,
                next_config_resolver: None,
                vitest_catalog: None,
                sources: snapshot.source_store_for(&root),
                workflow_documents: None,
                tsconfig_gate_project_inputs: None,
                config_path: Some(&config_path),
            },
        )
        .unwrap()
    };

    let expected = run(&baseline);
    let actual = run(&additive)
        .into_iter()
        .filter(|finding| finding.rule != MARKDOWN_MERMAID_VALIDATION)
        .collect::<Vec<_>>();

    assert_eq!(actual, expected);
}

#[test]
fn mermaid_invalid_include_glob_fails_markdown_prepare() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/no-mistakes-rules-quality/fixtures/rules/markdown-mermaid-validation");
    let mut config =
        config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    config.rules[0].include = vec!["[".to_string()];
    let error = run_filesystem_rules_with_config(&root, &config, &[]).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("rule `markdown-mermaid-validation` include contains invalid glob"),
        "{error:#}"
    );
}

#[test]
fn markdown_external_project_reports_request_relative_findings_and_attaches_observer_reads() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/filesystem-dispatch/markdown-external-project");
    let fixture = test_support::materialize_saved_fixture(&source);
    test_support::git_init(fixture.path());
    test_support::git_add_all(fixture.path());
    let root = codebase::ts_resolver::normalize_path(&fixture.path().join("request"));
    let config = config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let snapshot =
        codebase::ts_source::VisiblePathSnapshot::new_observed(&root, Some(Arc::clone(&observer)));
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    sources.read_path(&root.join("CLAUDE.md")).unwrap();
    let warmed_reads = sources.physical_read_count();
    let findings = run_filesystem_rules_with_config_snapshot_catalog_and_sources(
        &root,
        &config,
        &files,
        PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: None,
            snapshot: &snapshot,
            next_config_resolver: None,
            vitest_catalog: None,
            sources: Arc::clone(&sources),
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: None,
        },
    )
    .unwrap();
    let pairs = findings
        .iter()
        .map(|finding| (finding.rule.as_str(), finding.file.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        pairs,
        [
            (MARKDOWN_REACHABILITY, "../external-two/guide.md"),
            (MARKDOWN_REACHABILITY, "../external/guide.md"),
            (MARKDOWN_REACHABILITY, "docs/guide.md"),
            (MARKDOWN_STRUCTURE_BUDGET, "../external/over-budget.md"),
            (MARKDOWN_STRUCTURE_BUDGET, "docs/over-budget.md"),
        ],
        "only external and non-skipped nested Markdown projects produce request-relative findings"
    );
    assert!(
        sources.physical_read_count() > warmed_reads,
        "external analysis uses the caller's warmed source store"
    );
    let observed_reads = observer.source_read_snapshot();
    assert!(
        observed_reads.contains_key(&root.join("CLAUDE.md"))
            && observed_reads.contains_key(&fixture.path().join("external/suppressed.md"))
            && observed_reads.contains_key(&fixture.path().join("external/suppressed-link.md")),
        "external regular and symlink suppression reads stay attached to the caller's observer: {observed_reads:?}"
    );
}
