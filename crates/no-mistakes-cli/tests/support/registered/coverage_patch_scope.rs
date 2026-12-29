use crate::test_support::registered::run_all_with_session_config;
use git2::{IndexAddOption, Repository, Signature};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn fixture_dir(sub: &str) -> PathBuf {
    crate::test_support::rule_fixture_root("coverage-patch")
        .join("unchanged-scope")
        .join(sub)
}

fn commit_all(root: &Path, message: &str) {
    let repo = Repository::open(root).unwrap_or_else(|_| Repository::init(root).unwrap());
    let mut index = repo.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    let parents: Vec<_> = repo
        .head()
        .ok()
        .and_then(|head| head.peel_to_commit().ok())
        .into_iter()
        .collect();
    let parent_refs: Vec<_> = parents.iter().collect();
    repo.commit(Some("HEAD"), &author, &author, message, &tree, &parent_refs)
        .unwrap();
}

fn run_observed(
    root: &Path,
    config: &str,
) -> (
    no_mistakes::check_runner::CheckResults,
    BTreeSet<String>,
    std::collections::BTreeMap<&'static str, u64>,
) {
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let session =
        no_mistakes::codebase::analysis_session::AnalysisSession::new(Some(Arc::clone(&observer)));
    let results = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all_with_session_config(&session, root.to_path_buf(), Some(root.join(config))).unwrap()
    };
    let read_files = observer
        .source_read_snapshot()
        .into_keys()
        .map(|path| no_mistakes::codebase::ts_source::relative_slash_path(root, &path))
        .collect();
    let work = observer.snapshot().work;
    (results, read_files, work)
}

#[test]
fn coverage_patch_reads_only_changed_files_and_skips_unchanged_ones() {
    let fixture = crate::test_support::materialize_saved_fixture(&fixture_dir("base"));
    let root = fixture.path().canonicalize().unwrap();
    commit_all(&root, "base");

    // 1. Clean checkout: zero changed files -> only config read, zero source files read, zero advisories.
    let (clean, clean_reads, clean_work) = run_observed(&root, "config.yml");
    assert!(clean.rules.is_empty(), "{:?}", clean.rules);
    assert!(clean.advisories.is_empty(), "{:?}", clean.advisories);
    assert_eq!(
        clean_reads,
        BTreeSet::from(["config.yml".to_string()]),
        "clean coverage-patch must not read unchanged files"
    );
    assert_eq!(
        clean_work.get("changed_lines.computations").copied(),
        Some(1)
    );
    assert_eq!(clean_work.get("changed_lines.cache_hits").copied(), Some(1));
    assert_eq!(clean_work.get("changed_lines.diff_paths").copied(), None);

    // 2. One modified file -> reads only config, that changed file, and LCOV.
    let patch = fixture_dir("patch");
    std::fs::copy(patch.join("src/changed.ts"), root.join("src/changed.ts")).unwrap();
    let (modified, mod_reads, mod_work) = run_observed(&root, "config.yml");
    assert_eq!(modified.rules.len(), 1, "{:?}", modified.rules);
    assert_eq!(modified.rules[0].file, "src/changed.ts");
    assert_eq!(modified.rules[0].line, 3);
    assert!(modified.advisories.is_empty(), "{:?}", modified.advisories);
    assert_eq!(
        mod_reads,
        BTreeSet::from([
            "config.yml".to_string(),
            "coverage.lcov".to_string(),
            "src/changed.ts".to_string(),
        ]),
        "modified coverage-patch must read only config, changed files, and LCOV"
    );
    assert_eq!(mod_work.get("changed_lines.computations").copied(), Some(1));
    assert_eq!(mod_work.get("changed_lines.cache_hits").copied(), Some(1));
    assert_eq!(mod_work.get("changed_lines.diff_paths").copied(), Some(1));

    // 3. Added untracked file -> still reads only config, changed/added files, and LCOV.
    std::fs::copy(patch.join("src/added.ts"), root.join("src/added.ts")).unwrap();
    let (added, added_reads, added_work) = run_observed(&root, "config.yml");
    assert!(
        added
            .rules
            .iter()
            .any(|f| f.file == "src/added.ts" && f.target.as_deref() == Some("unanalyzable")),
        "{:?}",
        added.rules
    );
    assert_eq!(
        added_reads,
        BTreeSet::from([
            "config.yml".to_string(),
            "coverage.lcov".to_string(),
            "src/added.ts".to_string(),
            "src/changed.ts".to_string(),
        ]),
        "added-file coverage-patch must not read unchanged files"
    );
    assert_eq!(
        added_work.get("changed_lines.computations").copied(),
        Some(1)
    );
    assert_eq!(added_work.get("changed_lines.cache_hits").copied(), Some(1));
    assert_eq!(added_work.get("changed_lines.diff_paths").copied(), Some(2));
}

#[test]
fn coverage_patch_keeps_rename_and_suppression_semantics_without_reading_unchanged_files() {
    let fixture = crate::test_support::materialize_saved_fixture(&fixture_dir("base"));
    let root = fixture.path().canonicalize().unwrap();
    commit_all(&root, "base");

    let patch = fixture_dir("patch");
    std::fs::copy(
        patch.join("coverage-extended.lcov"),
        root.join("coverage.lcov"),
    )
    .unwrap();
    std::fs::copy(
        patch.join("src/changed-suppressed.ts"),
        root.join("src/changed.ts"),
    )
    .unwrap();
    std::fs::remove_file(root.join("outside/unselected.ts")).unwrap();
    std::fs::copy(patch.join("src/renamed.ts"), root.join("src/renamed.ts")).unwrap();

    // Unstaged rename from outside `include` + suppressed finding on changed file.
    let (unstaged, unstaged_reads, unstaged_work) = run_observed(&root, "config.yml");
    assert_eq!(unstaged.rules.len(), 1, "{:?}", unstaged.rules);
    assert_eq!(unstaged.rules[0].file, "src/renamed.ts");
    assert_eq!(unstaged.rules[0].line, 4);
    assert!(
        unstaged.advisories.is_empty(),
        "used suppression on changed file must not warn: {:?}",
        unstaged.advisories
    );
    assert_eq!(
        unstaged_reads,
        BTreeSet::from([
            "config.yml".to_string(),
            "coverage.lcov".to_string(),
            "src/changed.ts".to_string(),
            "src/renamed.ts".to_string(),
        ])
    );
    assert_eq!(
        unstaged_work.get("changed_lines.computations").copied(),
        Some(1)
    );
    assert_eq!(
        unstaged_work.get("changed_lines.cache_hits").copied(),
        Some(1)
    );
    assert_eq!(
        unstaged_work.get("changed_lines.diff_paths").copied(),
        Some(3)
    );

    // Same change committed against HEAD~1.
    commit_all(&root, "rename and suppress");
    let (committed, committed_reads, committed_work) = run_observed(&root, "config-head-prev.yml");
    assert_eq!(committed.rules.len(), 1, "{:?}", committed.rules);
    assert_eq!(committed.rules[0].file, "src/renamed.ts");
    assert_eq!(committed.rules[0].line, 4);
    assert!(
        committed.advisories.is_empty(),
        "{:?}",
        committed.advisories
    );
    assert_eq!(
        committed_reads,
        BTreeSet::from([
            "config-head-prev.yml".to_string(),
            "coverage.lcov".to_string(),
            "src/changed.ts".to_string(),
            "src/renamed.ts".to_string(),
        ])
    );
    assert_eq!(
        committed_work.get("changed_lines.computations").copied(),
        Some(1)
    );
    assert_eq!(
        committed_work.get("changed_lines.cache_hits").copied(),
        Some(1)
    );
    assert_eq!(
        committed_work.get("changed_lines.diff_paths").copied(),
        Some(3)
    );
}

#[test]
fn coverage_patch_skips_unchanged_directives_in_glob_without_reading_unselected_files() {
    let dir = crate::test_support::rule_fixture_root("coverage-patch").join("unchanged-directives");
    let fixture = crate::test_support::materialize_saved_fixture(&dir.join("base"));
    let root = fixture.path().canonicalize().unwrap();
    commit_all(&root, "base");

    let patch = dir.join("patch");
    for file in ["src/changed.ts", "src/deletion-only.ts"] {
        std::fs::copy(patch.join(file), root.join(file)).unwrap();
    }

    // With only coverage-patch configured, unchanged and deletion-only files are never read.
    let (only_cp, only_cp_reads, _) = run_observed(&root, "only-coverage-patch.yml");
    assert!(only_cp.rules.is_empty(), "{:?}", only_cp.rules);
    assert_eq!(
        only_cp_reads,
        BTreeSet::from([
            "coverage.lcov".to_string(),
            "only-coverage-patch.yml".to_string(),
            "src/changed.ts".to_string(),
        ]),
        "only coverage-patch must not read unchanged or deletion-only files"
    );
    assert_eq!(only_cp.advisories.len(), 1, "{:?}", only_cp.advisories);
    assert_eq!(only_cp.advisories[0].file, "src/changed.ts");
    assert_eq!(only_cp.advisories[0].line, 2);
    assert_eq!(only_cp.advisories[0].rule, "unused-disable-directive");

    // With a second rule scanning selected files, unchanged-only-cp.ts is still never read,
    // while unchanged/deletion-only files inside coverage-patch's glob do not emit false invalids.
    let (combined, combined_reads, _) = run_observed(&root, "enabled.yml");
    assert!(combined.rules.is_empty(), "{:?}", combined.rules);
    assert!(
        !combined_reads.contains("src/unchanged-only-cp.ts"),
        "coverage-patch must not add unchanged files to read scopes: {combined_reads:?}"
    );
    let advisories: Vec<_> = combined
        .advisories
        .iter()
        .map(|item| (item.file.as_str(), item.line, item.rule.as_str()))
        .collect();
    assert_eq!(
        advisories,
        vec![
            ("outside/unchanged.ts", 2, "invalid-disable-directive"),
            ("src/unchanged-doc.rs", 1, "invalid-disable-directive"),
            ("src/changed.ts", 2, "unused-disable-directive"),
        ]
    );
}

#[test]
fn repository_coverage_patch_config_scopes_src_tests_production_files() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let config = crate::config::v2::load_v2_config(
        &repo_root,
        Some(&repo_root.join(".github/coverage-patch.yml")),
    )
    .unwrap();
    let rule = config
        .rule_applications(crate::codebase::rules::coverage_patch::RULE_ID)
        .into_iter()
        .next()
        .unwrap();
    let filter =
        crate::codebase::rules::path_filter::RulePathFilter::new(&repo_root, &config, rule)
            .unwrap();

    for included in [
        "crates/no-mistakes/src/tests/mod.rs",
        "crates/no-mistakes/src/tests/plan.rs",
        "crates/no-mistakes/src/tests/impact.rs",
        "crates/no-mistakes/src/tests/graph.rs",
        "crates/no-mistakes/src/tests/plan/generate.rs",
    ] {
        assert!(
            filter.is_match(&repo_root.join(included)),
            "{included} must stay in coverage-patch scope"
        );
    }

    for excluded in [
        "crates/no-mistakes/src/tests/why_tests.rs",
        "crates/no-mistakes/src/tests/args/tests.rs",
        "crates/no-mistakes/src/tests/configured_plan/tests/changed_test_policy.rs",
        "crates/no-mistakes/src/ci/tests/foo.rs",
        "crates/no-mistakes/src/codebase/rules/coverage_patch/tests/foo.rs",
        "crates/no-mistakes-napi/src/tests/check.rs",
        "crates/no-mistakes/src/tests.rs",
    ] {
        assert!(
            !filter.is_match(&repo_root.join(excluded)),
            "{excluded} must stay outside coverage-patch scope"
        );
    }
}

#[test]
fn repository_coverage_patch_config_scopes_js_package_sources() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let config = crate::config::v2::load_v2_config(
        &repo_root,
        Some(&repo_root.join(".github/coverage-patch.yml")),
    )
    .unwrap();
    let rule = config
        .rule_applications(crate::codebase::rules::coverage_patch::RULE_ID)
        .into_iter()
        .next()
        .unwrap();
    let filter =
        crate::codebase::rules::path_filter::RulePathFilter::new(&repo_root, &config, rule)
            .unwrap();

    for included in [
        "packages/no-mistakes/index.js",
        "packages/no-mistakes/index.mjs",
        "packages/no-mistakes/planning.js",
        "packages/no-mistakes/diagnostics.js",
        "packages/no-mistakes/scripts/stage-native.js",
        "packages/eslint-plugin-no-mistakes/src/index.js",
        "packages/no-mistakes/test-timeout-policy/plugin.mjs",
        "packages/no-mistakes/sample.cjs",
    ] {
        assert!(
            filter.is_match(&repo_root.join(included)),
            "{included} must stay in coverage-patch scope"
        );
    }

    for excluded in [
        "packages/no-mistakes/scripts/api-tests/context.js",
        "packages/eslint-plugin-no-mistakes/bench/source-proof.mjs",
        "packages/no-mistakes/test-timeout-policy/plugin.test.mjs",
        "packages/no-mistakes/scripts/api.test.js",
        "packages/no-mistakes/scripts/api.test.cjs",
        "packages/eslint-plugin-no-mistakes/test/helpers.mjs",
        "packages/no-mistakes/fixtures/sample.js",
        "packages/no-mistakes/scripts/check-policy-test-helpers.js",
        "packages/no-mistakes/scripts/fixture-relative-path.js",
        "packages/eslint-plugin-no-mistakes/vitest.config.js",
    ] {
        assert!(
            !filter.is_match(&repo_root.join(excluded)),
            "{excluded} must stay outside coverage-patch scope"
        );
    }
}
