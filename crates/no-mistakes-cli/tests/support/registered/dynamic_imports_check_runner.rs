#[cfg(feature = "test-instrumentation")]
use no_mistakes_core::benchmark_support::{
    assert_core_analysis_reads, check_json, check_json_observed,
};
use no_mistakes_core::check_runner::{run_all_with_evidence, CheckResults};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::{
    FORBIDDEN_DEPENDENCIES, REQUIRE_STORYBOOK_STORIES, TEST_NO_UNMOCKED_DYNAMIC_IMPORTS,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::diagnostics::{InvocationGuard, InvocationObserver, TimingKind};
use no_mistakes_core::test_support::registered::run_all_with_session_config;
use no_mistakes_core::test_support::{materialize_gitignore_fixture, materialize_saved_fixture};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

fn initialize_git(root: &Path) {
    for args in [
        &["init", "-q", "--initial-branch=main"][..],
        &["add", "."][..],
    ] {
        let output = Command::new("git")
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
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn run_all(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
) -> anyhow::Result<CheckResults> {
    run_all_with_evidence(root, config_path, tsconfig_path, false, false)
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn benchmark_adapters_preserve_output_with_and_without_observers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/core-analysis")
        .canonicalize()
        .expect("performance fixture should exist");
    let plain_check = check_json(&root).expect("plain check should succeed");
    let (observed_check, check_diagnostics) =
        check_json_observed(&root, true).expect("observed check should succeed");
    assert_eq!(observed_check, plain_check);
    assert!(!check_diagnostics.work.is_empty());
    assert_core_analysis_reads(&check_diagnostics);
}

#[test]
fn run_all_keeps_dynamic_import_graph_within_filesystem_skips() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/dynamic-import-respects-filesystem-skip/fixture");
    let config = root.join(".no-mistakes.yml");
    let results = run_all(root, Some(config), None).unwrap();
    let finding = results
        .rules
        .iter()
        .find(|finding| finding.file == "tests/scoped.test.ts")
        .expect("skipped dynamic import remains reportable as unresolved");

    assert_eq!(finding.import.as_deref(), Some("../skipped/target"));
    assert_eq!(finding.target, None);
}

#[test]
fn supplemental_call_sources_collect_facts_once() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/finite-set-consistency/call-literals/supplemental-skipped");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = InvocationObserver::new(true);
    let results = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    let work = observer.snapshot().work;
    assert_eq!(work.get("check.fact_collections"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.catalog"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.independent"), Some(&1), "{work:#?}");
    assert_eq!(work.get("graph.builds"), Some(&1), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        work.get("parse.files")
    );
    assert!(results.rules.iter().any(|finding| {
        finding.rule == no_mistakes_core::codebase::rules::FINITE_SET_CONSISTENCY
    }));

    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(Arc::clone(&observer)));
    let supplemental_root = fixture.path().canonicalize().unwrap();
    let result = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        run_all_with_session_config(
            &session,
            supplemental_root.clone(),
            Some(fixture.path().join(".no-mistakes-supplemental.yml")),
        )
        .unwrap()
    };
    let work = observer.snapshot().work;
    let call_source = normalize_path(&supplemental_root.join("generated/schedules.test.mts"));
    let parse_attempts = session.work_snapshot().parse_attempts;
    assert!(
        parse_attempts
            .get(&call_source)
            .is_some_and(|count| *count == 1),
        "{parse_attempts:#?}"
    );
    assert_eq!(work.get("check.fact_collections"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.catalog"), Some(&1), "{work:#?}");
    assert_eq!(work.get("check.prepare.independent"), Some(&1), "{work:#?}");
    assert!(!work.contains_key("graph.builds"), "{work:#?}");
    assert_eq!(
        work.get("parse.files_after_extract"),
        work.get("parse.files")
    );
    assert!(result.rules.iter().any(|finding| {
        finding.rule == no_mistakes_core::codebase::rules::FINITE_SET_CONSISTENCY
    }));
}

#[test]
fn prepare_join_serial_time_does_not_exceed_its_wall_time() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/finite-set-consistency/call-literals/supplemental-skipped");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = InvocationObserver::with_progress(true, true);
    let results = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };
    assert!(results.rules.iter().any(|finding| {
        finding.rule == no_mistakes_core::codebase::rules::FINITE_SET_CONSISTENCY
    }));

    let snapshot = observer.snapshot();
    let wall = snapshot
        .timings
        .iter()
        .find(|timing| timing.label == "check.prepare" && timing.kind == TimingKind::Serial)
        .expect("check.prepare records the join wall")
        .duration;
    let serial = snapshot
        .timings
        .iter()
        .filter(|timing| {
            timing.label.starts_with("check.prepare") && timing.kind == TimingKind::Serial
        })
        .map(|timing| timing.duration)
        .sum::<Duration>();
    assert!(
        serial <= wall,
        "prepare serial {serial:?} exceeded wall {wall:?}: {:#?}",
        snapshot.timings
    );
    for label in ["check.prepare.catalog", "check.prepare.independent"] {
        let timing = snapshot
            .timings
            .iter()
            .find(|timing| timing.label == label)
            .unwrap_or_else(|| panic!("missing {label} in {:#?}", snapshot.timings));
        assert_eq!(
            timing.kind,
            TimingKind::Parallel,
            "{label} must not add into the prepare wall"
        );
        assert!(
            timing.duration <= wall,
            "{label} {:?} exceeded wall {wall:?}",
            timing.duration
        );
    }
    assert_eq!(snapshot.work.get("check.prepare.catalog"), Some(&1));
    assert_eq!(snapshot.work.get("check.prepare.independent"), Some(&1));
}

#[test]
fn aggregate_ignores_auto_tsconfig_but_honors_an_explicit_one() {
    let dir = materialize_gitignore_fixture("prepared-tsconfig");
    initialize_git(dir.path());

    let automatic = run_all(dir.path().to_path_buf(), None, None).unwrap();
    assert!(automatic
        .codebase
        .iter()
        .any(|finding| finding.export_name == "AliasedOrigin"));
    assert!(automatic.rules.iter().any(|finding| {
        finding.rule == TEST_NO_UNMOCKED_DYNAMIC_IMPORTS
            && finding.import.as_deref() == Some("@lib/lazy")
            && finding.target.is_none()
    }));
    assert!(automatic.rules.iter().any(|finding| {
        finding.rule == REQUIRE_STORYBOOK_STORIES
            && finding.target.as_deref() == Some("src/Button.tsx#Button")
    }));
    assert!(!automatic.rules.iter().any(|finding| {
        finding.rule == FORBIDDEN_DEPENDENCIES
            && finding.target.as_deref() == Some("src/forbidden.ts")
    }));
    assert!(
        automatic.queues.is_empty(),
        "an ignored auto-discovered tsconfig must not resolve queue aliases: {:#?}",
        automatic.queues
    );

    let explicit = run_all(
        dir.path().to_path_buf(),
        None,
        Some(Path::new("tsconfig.json").to_path_buf()),
    )
    .unwrap();
    assert!(
        !explicit
            .codebase
            .iter()
            .any(|finding| finding.export_name == "AliasedOrigin"),
        "{:#?}",
        explicit.codebase
    );
    assert!(explicit.rules.iter().any(|finding| {
        finding.rule == TEST_NO_UNMOCKED_DYNAMIC_IMPORTS
            && finding.target.as_deref() == Some("src/lazy.ts")
    }));
    assert!(explicit.rules.iter().any(|finding| {
        finding.rule == FORBIDDEN_DEPENDENCIES
            && finding.target.as_deref() == Some("src/forbidden.ts")
    }));
    assert!(!explicit.rules.iter().any(|finding| {
        finding.rule == REQUIRE_STORYBOOK_STORIES
            && finding.target.as_deref() == Some("src/Button.tsx#Button")
    }));
    assert!(explicit.queues.iter().any(|finding| {
        finding.kind == "unmatched-producer"
            && finding.file == "enqueue.ts"
            && finding.queue_file.as_deref() == Some("src/queues/emails.ts")
            && finding.job.as_deref() == Some("sendWelcome")
    }));
}

#[test]
fn run_all_dynamic_import_graph_excludes_gitignored_targets() {
    let dir = materialize_gitignore_fixture("transitive-visibility");
    let results = run_all(dir.path().to_path_buf(), None, None).unwrap();
    let finding = results
        .rules
        .iter()
        .find(|finding| finding.file == "tests/ignored-target.test.ts")
        .expect("ignored dynamic import remains reportable as unresolved");

    assert_eq!(finding.import.as_deref(), Some("../dynamic/ignored-target"));
    assert_eq!(finding.target, None);
}

#[test]
fn run_all_keeps_filesystem_files_when_fact_collection_is_needed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/facts-and-filesystem/fixture");
    let config = root.join(".no-mistakes.yml");

    let results = run_all(root, Some(config), None).unwrap();

    assert!(!results.rules.is_empty());
    assert!(results.rules.iter().any(|finding| {
        finding.rule == no_mistakes_core::codebase::rules::RUST_MAX_LINES_PER_FILE
    }));
    assert_eq!(results.rules.len(), 2);
    let mut rule_ids = vec![
        results.rules[0].rule.as_str(),
        results.rules[1].rule.as_str(),
    ];
    rule_ids.sort_unstable();
    assert_eq!(
        rule_ids,
        vec![
            no_mistakes_core::codebase::rules::RUST_MAX_LINES_PER_FILE,
            no_mistakes_core::codebase::rules::RUST_NO_INLINE_TESTS,
        ]
    );
}

#[test]
fn run_all_uses_package_tsconfigs_for_canonical_graph_rules() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/monorepo-tsconfig-catalog");
    let fixture = materialize_saved_fixture(&source);
    let results = run_all(fixture.path().to_path_buf(), None, None).unwrap();

    assert!(results.rules.iter().any(|finding| {
        finding.rule == FORBIDDEN_DEPENDENCIES
            && finding.file == "packages/app/src/api.ts"
            && finding.target.as_deref() == Some("sharp")
    }));
    assert!(results.rules.iter().any(|finding| {
        finding.rule == TEST_NO_UNMOCKED_DYNAMIC_IMPORTS
            && finding.file == "packages/lib/src/entry.ts"
            && finding.target.as_deref() == Some("packages/lib/src/lazy.ts")
    }));
}
