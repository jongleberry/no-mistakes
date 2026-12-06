use super::*;
use crate::config::v2::schema::{CheckCommandDef, CheckFileArgs};

#[test]
fn generic_only_repository_skips_test_file_discovery_and_graph() {
    let mut args = args(&["src/value.ts"]);
    args.root = generic_only_fixture();
    args.tsconfig = Some(args.root.join("missing-tsconfig.json"));
    let (report, stats) = generate_impacted_checks_with_stats(&args).unwrap();
    assert_eq!(command_strings(&report), ["eslint src/value.ts"]);
    assert_eq!((stats.framework_discoveries, stats.graph_builds), (0, 0));
}
#[test]
fn explicit_generic_only_skips_configured_frameworks_and_keeps_changed_files() {
    let mut args = args(&["src/value.ts"]);
    args.root = multi_framework_fixture();
    args.config = Some(generic_only_config());
    args.generic_only = true;
    let mut timing = timing::TimingTracker::new(false, true);
    let (report, stats) =
        super::super::generate_impacted_checks_with_timing(&args, &mut timing).unwrap();
    timing.finish_total();
    assert_eq!(
        command_strings(&report),
        ["echo always", "pnpm exec eslint"]
    );
    assert!(report
        .checks
        .iter()
        .all(|check| check.kind == CheckKind::Generic));
    assert_eq!(report.changed_files, ["src/value.ts"]);
    assert!(report.warnings.is_empty() && !report.fallback_triggered);
    assert_eq!((stats.framework_discoveries, stats.graph_builds), (0, 0));
    assert_eq!(
        timing
            .into_timings()
            .unwrap()
            .into_iter()
            .map(|item| item.phase)
            .collect::<Vec<_>>(),
        ["prepare", "generic-checks", "total"]
    );
}
#[test]
fn generic_checks_excludes_deleted_from_append() {
    let mut config = NoMistakesConfig::default();
    config.checks.commands = vec![
        CheckCommandDef {
            name: "eslint".into(),
            include: vec!["**/*.ts".into()],
            command: vec!["eslint".into()],
            file_args: CheckFileArgs::Append,
            ..Default::default()
        },
        CheckCommandDef {
            name: "only-deleted".into(),
            include: vec!["gone/**".into()],
            command: vec!["lint".into()],
            file_args: CheckFileArgs::Append,
            ..Default::default()
        },
        CheckCommandDef {
            name: "tsc".into(),
            include: vec!["**/*.ts".into()],
            command: vec!["tsc".into()],
            file_args: CheckFileArgs::None,
            ..Default::default()
        },
    ];
    let changed = vec!["a.ts".into(), "b.ts".into(), "gone/x.ts".into()];
    let deleted = ["a.ts".into(), "gone/x.ts".into()].into_iter().collect();
    let checks = generic_checks(&config, &changed, &deleted, false, None).unwrap();
    assert_eq!(
        checks
            .iter()
            .find(|check| check.name == "eslint")
            .unwrap()
            .command,
        ["eslint", "b.ts"]
    );
    assert!(!checks.iter().any(|check| check.name == "only-deleted"));
    assert!(checks.iter().any(|check| check.name == "tsc"));
}
#[test]
fn generic_checks_normalizes_dot_slash_globs() {
    let mut config = NoMistakesConfig::default();
    config.checks.commands = vec![CheckCommandDef {
        name: "eslint".into(),
        include: vec!["./src/**/*.ts".into()],
        command: vec!["eslint".into()],
        file_args: CheckFileArgs::Append,
        ..Default::default()
    }];
    let checks = generic_checks(
        &config,
        &["src/foo.ts".into()],
        &BTreeSet::new(),
        false,
        None,
    )
    .unwrap();
    assert_eq!(checks[0].command, ["eslint", "src/foo.ts"]);
}
#[test]
fn generic_checks_always_emits_for_empty_changes_and_keeps_normalized_files() {
    let mut config = NoMistakesConfig::default();
    config.checks.commands = vec![
        CheckCommandDef {
            name: "always".into(),
            command: vec!["echo".into(), "always".into()],
            file_args: CheckFileArgs::None,
            always: true,
            ..Default::default()
        },
        CheckCommandDef {
            name: "eslint".into(),
            include: vec!["src/**/*.ts".into()],
            command: vec!["eslint".into()],
            file_args: CheckFileArgs::Append,
            ..Default::default()
        },
    ];
    let changed = vec!["src/a.ts".into(), "src/b.ts".into()];
    let checks = generic_checks(&config, &changed, &BTreeSet::new(), false, None).unwrap();
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[0].files, changed);
    let skipped = generic_checks(&config, &changed, &BTreeSet::new(), true, None).unwrap();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].name, "eslint");
    let empty = generic_checks(&config, &[], &BTreeSet::new(), false, None).unwrap();
    assert_eq!(empty.len(), 1);
    assert!(empty[0].files.is_empty());
    let empty_skipped = generic_checks(&config, &[], &BTreeSet::new(), true, None).unwrap();
    assert!(empty_skipped.is_empty());
}

fn entrypoints_fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/impacted-checks/entrypoints"),
    )
}

#[test]
fn checks_commands_entrypoints_match_transitive_dependencies_and_skip_noise() {
    let run_generic = |files: &[&str]| {
        let mut request = args(files);
        request.root = entrypoints_fixture();
        request.generic_only = true;
        generate_impacted_checks_with_stats(&request).unwrap()
    };

    let (transitive, transitive_stats) = run_generic(&["src/billing.mts"]);
    assert_eq!(
        (
            transitive_stats.framework_discoveries,
            transitive_stats.graph_builds
        ),
        (0, 1)
    );
    assert_eq!(
        command_strings(&transitive),
        ["node scripts/explain/run.mts --shard a"]
    );
    assert_eq!(transitive.checks[0].name, "explain-shard-a");
    assert_eq!(transitive.checks[0].kind, CheckKind::Generic);
    assert_eq!(transitive.checks[0].files, ["src/billing.mts"]);

    let (unused, _) = run_generic(&["src/unused.mts"]);
    assert!(unused.checks.is_empty(), "{unused:#?}");
    assert_eq!(
        unused.empty_result.as_ref().map(|item| item.code.as_str()),
        Some("no-impacted-checks")
    );

    let (workflow, _) = run_generic(&[".github/workflows/ci.yml"]);
    assert!(workflow.checks.is_empty(), "{workflow:#?}");

    let (excluded, _) = run_generic(&["src/ignored.mts"]);
    assert!(excluded.checks.is_empty(), "{excluded:#?}");

    let (direct, direct_stats) = run_generic(&["scripts/explain/shard-b.mts"]);
    // `explain-shard-a` still builds the graph once to verify whether it depends on `shard-b.mts`.
    assert_eq!(direct_stats.graph_builds, 1);
    assert_eq!(
        command_strings(&direct),
        ["node scripts/explain/run.mts --shard b"]
    );

    let (included, include_stats) = run_generic(&["db/migrations/001.sql"]);
    assert_eq!(include_stats.graph_builds, 0);
    assert_eq!(
        command_strings(&included),
        [
            "node scripts/explain/run.mts --shard a",
            "node scripts/explain/run.mts --shard b",
        ]
    );

    let mut combined_request = args(&["src/billing.mts"]);
    combined_request.root = entrypoints_fixture();
    let (combined, combined_stats) =
        generate_impacted_checks_with_stats(&combined_request).unwrap();
    assert_eq!(combined_stats.graph_builds, 1);
    assert!(combined
        .checks
        .iter()
        .any(|check| check.name == "explain-shard-a"));

    let mut glob_request = args(&["src/unused.mts"]);
    glob_request.root = entrypoints_fixture();
    glob_request.config = Some(entrypoints_fixture().join("glob-entrypoints.yml"));
    glob_request.generic_only = true;
    let (glob_unused, _) = generate_impacted_checks_with_stats(&glob_request).unwrap();
    assert!(glob_unused.checks.is_empty(), "{glob_unused:#?}");
    assert_eq!(
        glob_unused
            .empty_result
            .as_ref()
            .map(|item| item.code.as_str()),
        Some("no-impacted-checks")
    );

    let mut config = NoMistakesConfig::default();
    config.checks.commands = vec![CheckCommandDef {
        name: "shard-a".into(),
        entrypoints: vec!["scripts/explain/shard-a.mts".into()],
        command: vec!["node".into(), "scripts/explain/run.mts".into()],
        file_args: CheckFileArgs::None,
        ..Default::default()
    }];
    let without_request = generic_checks(
        &config,
        &[
            "src/billing.mts".into(),
            "scripts/explain/shard-a.mts".into(),
        ],
        &BTreeSet::new(),
        false,
        None,
    )
    .unwrap();
    assert_eq!(without_request.len(), 1);
    assert_eq!(without_request[0].files, ["scripts/explain/shard-a.mts"]);
}
