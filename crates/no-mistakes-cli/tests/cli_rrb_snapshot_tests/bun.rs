use super::{assert_saved_fixture, assert_saved_fixture_report, c};

#[test]
fn bun_mock_registrations_and_test_forms() {
    assert_saved_fixture(
        "bun_mock_registrations",
        &[
            c(
                "mocks",
                "test-no-unmocked-dynamic-imports/fixture/bun",
                ".no-mistakes.yml",
            ),
            c(
                "bun",
                "test-no-unmocked-dynamic-imports/fixture/bun-audit/bun",
                ".no-mistakes.yml",
            ),
            c(
                "vitest",
                "test-no-unmocked-dynamic-imports/fixture/bun-audit/vitest",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn bun_selector_preload_covers_global_tests() {
    assert_saved_fixture(
        "bun_selector_preload",
        &[c(
            "selected",
            "test-no-unmocked-dynamic-imports/fixture/bun-selector-preload",
            "selector.yml",
        )],
    );
}

#[test]
fn bun_mock_order() {
    assert_saved_fixture(
        "bun_mock_order",
        &[
            c(
                "order",
                "test-no-unmocked-dynamic-imports/fixture/bun-order",
                ".no-mistakes.yml",
            ),
            c(
                "static_module",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-module",
                ".no-mistakes.yml",
            ),
            c(
                "static_await",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-await",
                ".no-mistakes.yml",
            ),
            c(
                "static_named",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-named",
                ".no-mistakes.yml",
            ),
            c(
                "static_side_effect",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-side-effect",
                ".no-mistakes.yml",
            ),
            c(
                "static_reexport",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-reexport",
                ".no-mistakes.yml",
            ),
            c(
                "static_indirect_call",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-indirect-call",
                ".no-mistakes.yml",
            ),
            c(
                "static_preload",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-preload",
                ".no-mistakes.yml",
            ),
            c(
                "static_late_call",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-late-call",
                ".no-mistakes.yml",
            ),
            c(
                "static_never_called",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-never-called",
                ".no-mistakes.yml",
            ),
            c(
                "static_unrelated_call",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-unrelated-call",
                ".no-mistakes.yml",
            ),
            c(
                "static_wrapper",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-wrapper",
                ".no-mistakes.yml",
            ),
            c(
                "static_async_order",
                "test-no-unmocked-dynamic-imports/fixture/bun-static-async-order",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn bun_loader_references() {
    assert_saved_fixture(
        "bun_loader_references",
        &[c(
            "references",
            "test-no-unmocked-dynamic-imports/fixture/bun-references",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn bun_cross_module_initializers() {
    let cases = [
        "single",
        "chain",
        "barrel",
        "namespace",
        "method",
        "unknown",
        "control",
        "exported",
        "passed",
    ]
    .map(|label| {
        c(
            label,
            &format!("test-no-unmocked-dynamic-imports/fixture/bun-cross-{label}"),
            ".no-mistakes.yml",
        )
    });
    assert_saved_fixture("bun_cross_module_initializers", &cases);
}

#[test]
fn bun_projected_calls() {
    let cases = [
        "conditional",
        "discard",
        "escape",
        "local",
        "phases",
        "registrations",
    ]
    .map(|label| {
        c(
            label,
            &format!("test-no-unmocked-dynamic-imports/fixture/bun-projection-{label}"),
            ".no-mistakes.yml",
        )
    });
    assert_saved_fixture("bun_projected_calls", &cases);
}

#[test]
fn bun_registration_timing_and_retry_defaults() {
    let root = "test-no-unmocked-dynamic-imports/fixture/bun-unread";
    assert_saved_fixture(
        "bun_registration_timing_and_retry_defaults",
        &[
            c("report", root, ".no-mistakes.yml"),
            c("ignore", root, "ignore.yml"),
            c(
                "inherited_retry",
                "test-no-retries/fixture/bun-modified-default",
                "../../configs/bun.yml",
            ),
        ],
    );
}

#[test]
fn bun_labeled_break_and_star_sibling() {
    assert_saved_fixture(
        "bun_labeled_break_and_star_sibling",
        &[
            c(
                "break_scope",
                "test-no-unmocked-dynamic-imports/fixture/bun-labeled-break",
                ".no-mistakes.yml",
            ),
            c(
                "star_sibling",
                "test-no-unmocked-dynamic-imports/fixture/bun-star-sibling",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn bun_selector_preserves_overlapping_runs_and_legacy_preloads() {
    let dir = "test-no-unmocked-dynamic-imports/fixture/bun-overlap";
    let reports = assert_saved_fixture_report(
        "bun_overlap",
        &[
            c("repository_alone", dir, "broad-alone.yml"),
            c("repository_bun_only", dir, "broad-bun-only.yml"),
            c("project_alone", dir, "project-alone.yml"),
            c("project_bun_only", dir, "project-bun-only.yml"),
            c("owner_no_setup", dir, "owner-no-setup.yml"),
            c("repository", dir, "broad.yml"),
            c("project", dir, "project.yml"),
            c("outside", dir, "outside.yml"),
            c("vitest", dir, "vitest.yml"),
        ],
        &[],
        &[],
    );
    for case in ["repository", "project"] {
        let rules = reports[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0]["import"], "bun-only");
    }
    for (alone, selected) in [
        ("repository_alone", "repository_bun_only"),
        ("project_alone", "project_bun_only"),
    ] {
        assert_eq!(reports[alone]["exitCode"], 0);
        assert_eq!(reports[alone], reports[selected]);
    }
    assert_eq!(
        reports["owner_no_setup"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    for case in ["outside", "vitest"] {
        assert_eq!(reports[case]["exitCode"], 0);
    }
}

#[test]
fn bun_coverage_by_execution() {
    let cases = [
        "helper",
        "preload",
        "setup-preload",
        "chain",
        "preload-cut",
        "preload-order",
        "retry-alias",
        "suites",
        "outer",
        "named",
        "missing",
        "unknown",
        "retry",
    ];
    let mut inputs = Vec::new();
    for name in cases {
        let dir = format!("test-no-unmocked-dynamic-imports/fixture/bun-coverage-{name}");
        inputs.push(c(name, &dir, ".no-mistakes.yml"));
        match name {
            "preload" => inputs.push(c("preload-ignore", &dir, "ignore.yml")),
            "retry" => inputs.push(c("retry-ignore", &dir, "ignore.yml")),
            _ => {}
        }
    }
    assert_saved_fixture("bun_coverage_by_execution", &inputs);
}

#[test]
fn bun_selector_preserves_preload_order_for_global_and_imported_tests() {
    let dir = "test-no-unmocked-dynamic-imports/fixture/bun-selector-order";
    let reports = assert_saved_fixture_report(
        "bun_selector_order",
        &[
            c("global", dir, "selector.yml"),
            c("imported", dir, "imported.yml"),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["global"], reports["imported"]);
    let rules = reports["global"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["file"], "early.ts");
}

#[test]
fn bun_loader_cuts() {
    let cases = ["loader", "both", "early", "static"].map(|label| {
        c(
            label,
            &format!("test-no-unmocked-dynamic-imports/fixture/bun-loader-cuts/{label}"),
            ".no-mistakes.yml",
        )
    });
    assert_saved_fixture("bun_loader_cuts", &cases);
}
