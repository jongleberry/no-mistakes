use crate::codebase::rules::filesystem_dispatch::*;
use crate::codebase::rules::{RUST_MAX_LINES_PER_FILE, RUST_NO_INLINE_TESTS};
use std::path::PathBuf;

/// Cover all dispatch branches with the saved workflow and test file.
#[test]
fn dispatch_with_files_covers_all_rule_branches() {
    let (fixture, config_path) = prepared_rules(filesystem_rule_ids());
    let files = [
        ".github/workflows/ci.yml",
        "vitest.default-excludes.config.ts",
        "vitest.default-excludes.config.test.ts",
    ]
    .map(|path| fixture.path().join(path));
    let findings =
        run_filesystem_rules_with_files(fixture.path(), Some(&config_path), &files).unwrap();
    assert!(
        findings.is_empty(),
        "clean minimal workflow fixture should produce no findings: {findings:?}"
    );
}

/// Cover all dispatch branches via `run_filesystem_rules`.
/// Each rule's own `check()` fn is called; with an empty/non-git directory
/// discover_files returns nothing, so no findings are emitted.
#[test]
fn dispatch_standalone_covers_all_rule_branches() {
    let (fixture, config_path) = prepared_rules(filesystem_rule_ids());
    let findings = run_filesystem_rules(fixture.path(), Some(&config_path)).unwrap();
    assert!(
        findings.is_empty(),
        "empty directory should produce no findings: {findings:?}"
    );
}

/// Cover the false branches of the `if rule_enabled(...)` guards for
/// `RUST_MAX_LINES_PER_FILE` and `RUST_NO_INLINE_TESTS` by running with a
/// config that omits those two rules, exercising the skip paths.
#[test]
fn dispatch_with_files_skips_disabled_rules() {
    // Omit RUST_MAX_LINES_PER_FILE and RUST_NO_INLINE_TESTS from the config.
    let rules_without_rust: Vec<&str> = filesystem_rule_ids()
        .iter()
        .copied()
        .filter(|&rule| rule != RUST_MAX_LINES_PER_FILE && rule != RUST_NO_INLINE_TESTS)
        .collect();
    let (fixture, config_path) = prepared_rules(&rules_without_rust);
    let files = [
        ".github/workflows/ci.yml",
        "vitest.default-excludes.config.ts",
        "vitest.default-excludes.config.test.ts",
    ]
    .map(|path| fixture.path().join(path));
    let findings =
        run_filesystem_rules_with_files(fixture.path(), Some(&config_path), &files).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn workflow_rules_share_parsed_sources_and_cached_syntax_errors() {
    use crate::codebase::ts_source::{FileInventory, SourceStore, VisiblePathSnapshot};
    use std::sync::Arc;

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/performance/shared-workflow-yaml"),
    );
    let config_path = root.join(".no-mistakes.yml");
    let config = crate::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let files = [
        root.join(".github/workflows/check.yml"),
        root.join(".github/workflows/malformed.yml"),
    ];
    let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let sources = Arc::new(SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(Arc::clone(&observer)),
    ));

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
            config_path: Some(&config_path),
        },
    )
    .unwrap();

    let rules_for = |file: &str| {
        findings
            .iter()
            .filter(|finding| finding.file == file)
            .map(|finding| finding.rule.as_str())
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        rules_for(".github/workflows/check.yml"),
        [
            crate::codebase::rules::github_actions_download_integrity::RULE_ID,
            crate::codebase::rules::github_actions_job_timeouts::RULE_ID,
            crate::codebase::rules::github_actions_max_inline_script_lines::RULE_ID,
            crate::codebase::rules::github_actions_step_timeouts::RULE_ID,
        ]
        .into()
    );
    assert_eq!(
        rules_for(".github/workflows/malformed.yml"),
        [
            crate::codebase::rules::github_actions_download_integrity::RULE_ID,
            crate::codebase::rules::github_actions_job_timeouts::RULE_ID,
            crate::codebase::rules::github_actions_max_inline_script_lines::RULE_ID,
            crate::codebase::rules::github_actions_step_timeouts::RULE_ID,
        ]
        .into()
    );
    let download_failure = findings
        .iter()
        .find(|finding| {
            finding.file == ".github/workflows/malformed.yml"
                && finding.rule
                    == crate::codebase::rules::github_actions_download_integrity::RULE_ID
        })
        .unwrap();
    assert_eq!(download_failure.target.as_deref(), Some("unanalyzable"));
    let work = observer.snapshot().work;
    assert_eq!(work["yaml.requests"], 8);
    assert_eq!(work["yaml.parses"], 2);
    assert_eq!(work["yaml.cache_hits"], 6);
}

#[test]
fn prepared_dispatch_rejects_tsconfig_gate_without_workflow_documents() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/tsconfig-gate-coverage/missing-ci");
    let config_path = root.join(".no-mistakes.yml");
    let config = crate::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &[]);

    let error = run_filesystem_rules_with_config_snapshot_catalog_and_sources(
        &root,
        &config,
        &[],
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
    .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("prepared workflow documents and project inputs are required"),
        "{error:#}"
    );
}
