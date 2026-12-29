use super::*;
use crate::codebase::rules::postgres_lock_inventory as rule;
use std::path::Path;

fn fixture(name: &str) -> PathBuf {
    crate::test_support::fixture_root("postgres-lock-inventory-owner").join(name)
}

fn options(root: &Path, config: &str) -> PostgresLockInventoryOptions {
    PostgresLockInventoryOptions {
        root: root.to_path_buf(),
        config: Some(PathBuf::from(config)),
        write_baseline: false,
    }
}

#[test]
fn requires_complete_stable_input_guards_for_joined_predicates() {
    let report = run(&options(&fixture("predicates"), ".no-mistakes.yml")).unwrap();
    insta::assert_snapshot!(
        "guarded_predicates",
        serde_json::to_string_pretty(&report).unwrap()
    );
    let gaps: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|gap| (gap.line, gap.reason.as_str()))
        .collect();
    let incomplete = "executor SQL alternatives are incomplete";
    // No guard, partial guard, changed length, and rebound input.
    assert_eq!(
        gaps,
        [
            (16, incomplete),
            (25, incomplete),
            (35, incomplete),
            (45, incomplete)
        ]
    );
}

#[test]
fn rejects_invalid_baseline_contents_and_paths() {
    for (scenario, config, expected) in [
        ("invalid", "syntax.yml", "expected ident"),
        ("invalid", "version.yml", "unsupported version 3"),
        ("invalid", "path.yml", "repository-relative path"),
        ("invalid", "absolute.yml", "repository-relative path"),
        ("invalid", "duplicate.yml", "duplicate baseline site"),
        (
            "invalid",
            "empty-identity.yml",
            "empty baseline site identity",
        ),
        (
            "invalid",
            "empty-helper.yml",
            "helpers must be non-empty names",
        ),
        (
            "invalid",
            "unanalyzed-zero.yml",
            "baseline unanalyzed count must be positive",
        ),
        (
            "invalid",
            "unanalyzed-duplicate.yml",
            "duplicate baseline unanalyzed entry",
        ),
        (
            "invalid",
            "unanalyzed-empty.yml",
            "empty baseline unanalyzed identity",
        ),
        (
            "invalid",
            "unanalyzed-key-empty.yml",
            "empty baseline unanalyzed identity",
        ),
        (
            "invalid",
            "unanalyzed-key-line.yml",
            "keyed baseline unanalyzed entry cannot specify a line",
        ),
        (
            "invalid",
            "unanalyzed-key-count.yml",
            "keyed baseline unanalyzed count must be 1",
        ),
        (
            "invalid",
            "unanalyzed-key-duplicate.yml",
            "duplicate baseline unanalyzed entry",
        ),
        (
            "invalid",
            "invalid-baseline-unanalyzed.yml",
            "baselineUnanalyzed",
        ),
        (
            "queries",
            "directory-baseline.yml",
            "must be a regular file",
        ),
    ] {
        let error = run(&options(&fixture(scenario), config)).unwrap_err();
        assert!(
            format!("{error:#}").contains(expected),
            "{config}: {error:#}"
        );
    }
}

#[test]
fn normalizes_root_and_bootstraps_the_default_baseline_directory() {
    let fixture = crate::test_support::materialize_saved_fixture(&fixture("queries"));
    let root = fixture.path();
    crate::test_support::git_init(root);
    crate::test_support::git_commit_all(root, "save the initial SQL fixture");
    let mut write = options(&root.join("nested").join(".."), "config.yml");
    write.write_baseline = true;
    let report = run(&write).unwrap();
    assert!(report.baseline_updated);
    assert_eq!(report.baseline_file, ".no-mistakes/postgres-locks.json");
    assert_eq!(report.sites.len(), 1);
    let site = &report.sites[0];
    assert_eq!(site.file, "queries.sql");
    let bytes = std::fs::read(root.join(&report.baseline_file)).unwrap();
    let written =
        LockInventoryBaseline::from_json_lines(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let mut expected = LockInventoryBaseline::default();
    expected.sites.push(LockInventoryBaselineSite {
        key: site.key.clone(),
        file: site.file.clone(),
        category: site.category.clone(),
    });
    assert_eq!(written, expected);
    let read = run(&options(root, "config.yml")).unwrap();
    assert_eq!(read.sites, report.sites);
    assert!(read.added.is_empty());
    assert!(read.removed.is_empty());
}

#[cfg(unix)]
#[test]
fn baseline_bootstrap_rejects_external_and_dangling_directory_symlinks() {
    let external = tempfile::tempdir().unwrap();
    for (target, expected) in [
        (external.path().to_path_buf(), "outside the repository"),
        (external.path().join("missing"), "broken symbolic link"),
    ] {
        let fixture = crate::test_support::materialize_saved_fixture(&fixture("queries"));
        let root = fixture.path();
        std::os::unix::fs::symlink(&target, root.join(".no-mistakes")).unwrap();
        let mut options = options(root, "config.yml");
        options.write_baseline = true;
        let error = run(&options).unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
        assert!(!target.join("postgres-locks.json").exists());
    }
}

#[test]
fn reports_sql_parse_and_read_gaps_alongside_other_files() {
    let base = fixture("queries");
    let root = base.parent().unwrap();
    let files = [
        base.join("queries.sql"),
        root.join("invalid/malformed.sql"),
        root.join("missing.sql"),
    ];
    let session = AnalysisSession::new(None);
    let config = session
        .config(root, Some(Path::new("queries/config.yml")))
        .unwrap();
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let facts = crate::codebase::postgres::prepare_rule_sql_facts(
        root,
        &files,
        std::sync::Arc::clone(&sources),
        &config,
        &[rule::RULE_ID],
    )
    .unwrap();
    let report =
        rule::inventory_with_files_sources_and_facts(root, &config, &files, &sources, &facts)
            .unwrap();
    assert_eq!(report.counts["for-update"], 1);
    assert_eq!(report.unanalyzed.len(), 2);
    assert_eq!(report.unanalyzed[0].file, "invalid/malformed.sql");
    assert!(report.unanalyzed[0].reason.contains("parsed"));
    assert_eq!(report.unanalyzed[1].file, "missing.sql");
    assert!(report.unanalyzed[1].reason.contains("read"));
    assert_eq!(report.unanalyzed_by_directory["invalid"], 1);
    assert_eq!(report.unanalyzed_by_directory["."], 1);
    assert_eq!(
        report.unanalyzed_by_reason["SQL could not be parsed completely"],
        1
    );
    assert_eq!(
        report.unanalyzed_by_reason["SQL source could not be read"],
        1
    );
}

#[test]
fn deleted_tracked_baseline_cannot_bootstrap_new_lock_sites() {
    let fixture = crate::test_support::materialize_saved_fixture(&fixture("tracked"));
    let root = fixture.path();
    crate::test_support::git_init(root);
    crate::test_support::git_add_force(root, &["baseline.json", "config.yml", "queries.sql"]);
    std::fs::remove_file(root.join("baseline.json")).unwrap();
    let mut write = options(root, "config.yml");
    write.write_baseline = true;
    let error = run(&write).unwrap_err();
    assert!(format!("{error:#}").contains("tracked baseline cannot be reinitialized"));
    assert!(!root.join("baseline.json").exists());
}

#[test]
fn staged_baseline_deletion_cannot_bootstrap_new_lock_sites() {
    let fixture = crate::test_support::materialize_saved_fixture(&fixture("tracked"));
    let root = fixture.path();
    crate::test_support::git_init(root);
    crate::test_support::git_commit_all(root, "save an empty lock baseline");
    git(root, &["rm", "--", "baseline.json"]);

    let mut write = options(root, "config.yml");
    write.write_baseline = true;
    let error = run(&write).unwrap_err();
    assert!(format!("{error:#}").contains("tracked baseline cannot be reinitialized"));
    assert!(!root.join("baseline.json").exists());

    git(
        root,
        &[
            "restore",
            "--source=HEAD",
            "--staged",
            "--worktree",
            "--",
            "baseline.json",
        ],
    );
    let error = run(&write).unwrap_err();
    assert!(format!("{error:#}").contains("baseline may only go down"));
    assert!(root.join("baseline.json").is_file());
}

#[test]
fn inventories_only_the_configured_transaction_callback() {
    let report = run(&options(&fixture("callbacks"), "config.yml")).unwrap();
    let [site] = report.added.as_slice() else {
        panic!("expected one callback lock, got {:?}", report.added);
    };
    assert_eq!(site.file, "queries.ts");
    assert_eq!(site.line, 5);
    assert_eq!(site.category, "for-update");
    // Line 11 replaces the callback's own query method, which is a gap too.
    let gaps: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|gap| (gap.file.as_str(), gap.line, gap.reason.as_str()))
        .collect();
    let reason = "executor SQL could not be resolved";
    assert_eq!(
        gaps,
        [("queries.ts", 11, reason), ("queries.ts", 12, reason)]
    );
    assert!(report.unanalyzed.iter().all(|gap| gap.key.is_some()));
}

fn git(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn publish_and_staged_deletion_enforce_parent_and_file_invariants() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let baseline = LockInventoryBaseline::default().into_json_lines().unwrap();
    super::write::publish_bytes(root, "nested/sub/baseline.json", &baseline, false).unwrap();
    assert!(
        super::write::publish_bytes(root, "nested/sub/baseline.json", &baseline, false).is_err()
    );
    super::write::publish_bytes(root, "nested/sub/baseline.json", &baseline, true).unwrap();
    assert!(super::write::publish_bytes(root, "nested/sub", &baseline, true).is_err());
    assert!(super::write::publish_bytes(root, "missing.json", &baseline, true).is_err());
    assert!(super::write::staged_deletion(root, "baseline.json").is_err());

    let dir_err = run(&PostgresLockInventoryOptions {
        root: fixture("queries"),
        config: Some(PathBuf::from("directory-baseline.yml")),
        write_baseline: true,
    })
    .unwrap_err();
    assert!(!format!("{dir_err:#}").is_empty());
}

#[test]
fn separates_transaction_identity_from_opaque_handoffs() {
    let report = run(&options(&fixture("ledger"), ".no-mistakes.yml")).unwrap();
    insta::assert_snapshot!(
        "transaction_identity",
        serde_json::to_string_pretty(&report).unwrap()
    );
    let locks: Vec<_> = report
        .sites
        .iter()
        .map(|s| (s.line, s.category.as_str()))
        .collect();
    assert_eq!(locks, [(16, "for-update"), (22, "for-update")]);
    let gaps: Vec<_> = report.unanalyzed.iter().map(|g| g.line).collect();
    // Optional callback, unknown method and a stored alias that escapes.
    assert_eq!(gaps, [10, 15, 29]);
}

#[test]
fn executor_intersections_inventory_both_options_fallbacks() {
    let report = run(&options(&fixture("intersections"), "config.yml")).unwrap();
    assert!(report.unanalyzed.is_empty(), "{:?}", report.unanalyzed);
    let sites = report
        .added
        .iter()
        .map(|site| (site.file.as_str(), site.line, site.category.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        sites,
        [
            ("intersection.ts", 6, "for-update"),
            ("plain.ts", 6, "for-update")
        ]
    );
}

#[test]
fn executor_intersections_require_proof_and_readable_sql() {
    let report = run(&options(&fixture("intersections-controls"), "config.yml")).unwrap();
    let lines = report
        .added
        .iter()
        .map(|site| site.line)
        .collect::<Vec<_>>();
    assert_eq!(lines, [5, 10]);
    let gaps = report
        .unanalyzed
        .iter()
        .map(|site| site.line)
        .collect::<Vec<_>>();
    assert_eq!(gaps, [15, 20, 26, 36, 41, 46]);
}

#[test]
fn executor_intersections_with_opaque_members_are_unanalyzed() {
    let report = run(&options(&fixture("intersections-opaque"), "config.yml")).unwrap();
    assert!(report.added.is_empty(), "{:?}", report.added);
    let gaps = report
        .unanalyzed
        .iter()
        .map(|site| site.line)
        .collect::<Vec<_>>();
    assert_eq!(
        gaps,
        [4, 8, 13, 17, 21, 29, 35, 40, 45, 49, 53, 58, 62, 5, 4]
    );
}

#[test]
fn executor_intersections_check_configured_member_overrides() {
    let report = run(&options(&fixture("intersections-members"), "config.yml")).unwrap();
    let locks = report
        .added
        .iter()
        .map(|site| site.line)
        .collect::<Vec<_>>();
    let gaps = report
        .unanalyzed
        .iter()
        .map(|site| site.line)
        .collect::<Vec<_>>();
    assert_eq!((locks, gaps), (vec![6, 12], vec![18]));
}

#[test]
fn executor_intersections_distinguish_passing_the_receiver_from_its_function() {
    let report = run(&options(&fixture("intersections-helpers"), "config.yml")).unwrap();
    let sites = report
        .added
        .iter()
        .map(|s| (s.file.as_str(), s.line))
        .collect::<Vec<_>>();
    let gaps = report
        .unanalyzed
        .iter()
        .map(|s| (s.file.as_str(), s.line))
        .collect::<Vec<_>>();
    assert_eq!(sites, [("function-only.ts", 12)]);
    assert_eq!(gaps, [("full-intersection.ts", 13), ("full-plain.ts", 13)]);
}

#[test]
fn bare_and_braced_literal_lists_have_three_proven_lock_alternatives() {
    let report = run(&options(&fixture("predicate-controls"), ".no-mistakes.yml")).unwrap();
    let locks: Vec<_> = report
        .sites
        .iter()
        .map(|s| (s.file.as_str(), s.category.as_str()))
        .collect();
    assert_eq!(
        locks,
        [
            [("src/braced.ts", "for-share"); 3],
            [("src/literal.ts", "for-share"); 3]
        ]
        .concat()
    );
    let gaps: Vec<_> = report
        .unanalyzed
        .iter()
        .map(|gap| gap.file.as_str())
        .collect();
    assert_eq!(
        gaps,
        [
            "src/conditional.ts",
            "src/destructure.ts",
            "src/expression.ts",
            "src/getter.ts",
            "src/mixed.ts",
            "src/multiple.ts",
            "src/nested.ts",
            "src/optional.ts",
            "src/positive.ts",
            "src/second-guard.ts",
            "src/second.ts",
            "src/splice.ts",
        ]
    );
}

#[test]
fn assertion_assignment_still_visits_the_computed_target() {
    let report = run(&options(&fixture("computed-store"), ".no-mistakes.yml")).unwrap();
    let locks: Vec<_> = report
        .sites
        .iter()
        .map(|s| (s.line, s.category.as_str()))
        .collect();
    assert_eq!(locks, [(15, "for-share")]);
    assert!(report.unanalyzed.is_empty());
}

#[test]
fn escaped_options_keep_declared_executors_until_reassigned() {
    let report = run(&options(&fixture("escaped-options"), ".no-mistakes.yml")).unwrap();
    insta::assert_snapshot!(
        "escaped_options",
        serde_json::to_string_pretty(&report).unwrap()
    );
}
