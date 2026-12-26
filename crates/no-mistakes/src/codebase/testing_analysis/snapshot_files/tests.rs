use super::{is_snapshot_path, snapshot_owner_candidate, SnapshotKind};
use std::path::Path;

#[test]
fn classifies_conventional_snapshot_files_and_directories() {
    for path in [
        "other/lantern.test.ts.snap",
        "crates/core/tests/snapshots/core__render.snap.new",
        "test/kettle.test.mjs.snapshot",
        "tests/__snapshots__/test_api.ambr",
        "Tests/OrderTests.Render.verified.txt",
        "Tests/OrderTests.Render.received.json",
        "src/__snapshots__/widget.ts",
        "Tests/__Snapshots__/WidgetTests.swift",
        "e2e/harbor.spec.ts-snapshots/hero-chromium-linux.png",
        "e2e/harbor.spec.ts-snapshots/nested/panel-linux.txt",
    ] {
        assert!(is_snapshot_path(path), "expected snapshot: {path}");
    }
}

#[test]
fn keeps_ordinary_tests_and_non_snapshot_directories() {
    for path in [
        "reader.test.ts",
        "src/snapshots/query.test.ts",
        "oxlint-snapshots/a.spec.mts",
        "helper-tracing-shared-snapshots/src/db.test.mts",
        "src/__tests__/email.received.ts",
        "src/user.verified.test.ts",
        "src/__tests__/order.verified.cs",
        "Tests/Verify.received.swift",
        "contracts/widget.snapshot",
    ] {
        assert!(!is_snapshot_path(path), "expected non-snapshot: {path}");
    }
}

#[test]
fn resolves_owner_candidates_within_root_boundary() {
    let root = Path::new("/repo/host.spec.ts-snapshots/workspace");
    assert_eq!(
        snapshot_owner_candidate(
            root,
            &root.join("e2e/harbor.spec.ts-snapshots/nested/panel.txt"),
        ),
        Some((root.join("e2e/harbor.spec.ts"), SnapshotKind::PlaywrightDir))
    );
    assert_eq!(
        snapshot_owner_candidate(root, &root.join("__snapshots__/lantern.test.ts.snap")),
        Some((root.join("lantern.test.ts"), SnapshotKind::ExternalSnap))
    );
    assert_eq!(
        snapshot_owner_candidate(root, &root.join("test/kettle.test.mjs.snapshot")),
        Some((root.join("test/kettle.test.mjs"), SnapshotKind::NodeSibling))
    );
    assert_eq!(
        snapshot_owner_candidate(root, &root.join("other/lantern.test.ts.snap")),
        None
    );
    assert_eq!(
        snapshot_owner_candidate(root, &root.join("src/plain.test.ts")),
        None
    );
}

#[test]
fn external_snapshot_keeps_fallback_owners_outside_scoped_jest_or_bun_suites() {
    use crate::codebase::testing_analysis::{
        project_filter::ProjectTestFilter, runner::TestRunner, test_filter::TestFileFilter,
    };

    let root = Path::new("/repo");
    let jest = ProjectTestFilter::from_patterns(&["jest/**/*.test.ts".to_string()], &[]).unwrap();
    let bun = ProjectTestFilter::from_patterns(
        &["bun/**/*.test.ts".to_string()],
        &["bun/skipped.test.ts".to_string()],
    )
    .unwrap();
    let filter =
        TestFileFilter::with_filters(None, vec![(TestRunner::Jest, jest), (TestRunner::Bun, bun)]);

    assert!(filter.is_snapshot_owner_for(
        root,
        &root.join("jest/a.test.ts"),
        SnapshotKind::ExternalSnap
    ));
    assert!(filter.is_snapshot_owner_for(
        root,
        &root.join("bun/a.test.ts"),
        SnapshotKind::ExternalSnap
    ));
    assert!(!filter.is_snapshot_owner_for(
        root,
        &root.join("bun/skipped.test.ts"),
        SnapshotKind::ExternalSnap
    ));
    assert!(filter.is_snapshot_owner_for(
        root,
        &root.join("unit/reader.test.ts"),
        SnapshotKind::ExternalSnap
    ));

    let vitest =
        ProjectTestFilter::from_patterns(&["vitest/**/*.test.ts".to_string()], &[]).unwrap();
    let with_vitest = TestFileFilter::with_filters(None, vec![(TestRunner::Vitest, vitest)]);
    assert!(!with_vitest.is_snapshot_owner_for(
        root,
        &root.join("unit/reader.test.ts"),
        SnapshotKind::ExternalSnap
    ));
}

#[test]
fn always_include_overrides_suite_excludes_for_every_snapshot_owner_kind() {
    use crate::codebase::testing_analysis::{
        project_filter::ProjectTestFilter, runner::TestRunner, test_filter::TestFileFilter,
    };

    let root = Path::new("/repo");
    let cases = [
        (
            TestRunner::Vitest,
            "vitest/*.test.ts",
            "vitest/skipped.test.ts",
            SnapshotKind::ExternalSnap,
        ),
        (
            TestRunner::Jest,
            "jest/*.test.ts",
            "jest/skipped.test.ts",
            SnapshotKind::ExternalSnap,
        ),
        (
            TestRunner::Bun,
            "bun/*.test.ts",
            "bun/skipped.test.ts",
            SnapshotKind::ExternalSnap,
        ),
        (
            TestRunner::Node,
            "node/*.test.mjs",
            "node/skipped.test.mjs",
            SnapshotKind::NodeSibling,
        ),
        (
            TestRunner::Playwright,
            "e2e/*.spec.ts",
            "e2e/skipped.spec.ts",
            SnapshotKind::PlaywrightDir,
        ),
    ];
    let filters = cases
        .iter()
        .map(|&(runner, include, exclude, _)| {
            (
                runner,
                ProjectTestFilter::from_patterns(&[include.to_string()], &[exclude.to_string()])
                    .unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let mut config = crate::config::v2::NoMistakesConfig::default();
    config.tests.impact.always_include_tests = cases
        .iter()
        .map(|&(_, _, excluded_file, _)| excluded_file.to_string())
        .collect();

    let plan_filter = TestFileFilter::from_prepared_projects(root, &config, &[], filters.clone());
    let impact_filter =
        TestFileFilter::for_impact_from_prepared_projects(root, &config, &[], filters);

    for (_, _, excluded_file, kind) in cases {
        let test_path = root.join(excluded_file);
        assert!(
            !plan_filter.is_snapshot_owner_for(root, &test_path, kind),
            "plan filter should keep excluding {excluded_file}"
        );
        assert!(
            impact_filter.is_snapshot_owner_for(root, &test_path, kind),
            "impact filter should include {excluded_file}"
        );
    }
}
