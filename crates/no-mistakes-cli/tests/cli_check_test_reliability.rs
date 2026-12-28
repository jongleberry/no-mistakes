use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use std::process::Command;

#[test]
fn test_reliability_check_json_snapshot() {
    let root = rules_path("test-no-retries", "fixture", "report");
    let cases = [
        "audit",
        "audit-partial",
        "audit-malformed",
        "audit-workflow",
        "default",
        "allowlist",
        "workflow-action",
        "blank-reason",
        "malformed",
        "static-shapes",
        "followups",
        "local-playwright",
        "local-playwright-default",
        "playwright-export-shapes",
        "serial-disable-line",
        "wrapped-fixtures",
        "wrapped-fixtures-configured",
    ]
    .map(|name| {
        let root = match name {
            "audit-malformed" => rules_path("test-no-retries", "fixture", "malformed"),
            "audit-workflow" => rules_path("test-no-retries", "fixture", "workflow-action"),
            "audit" | "audit-partial" => rules_path("test-no-retries", "fixture", "audit"),
            "workflow-action" | "blank-reason" => {
                rules_path("test-no-retries", "fixture", "workflow-action")
            }
            "malformed"
            | "static-shapes"
            | "playwright-export-shapes"
            | "followups"
            | "serial-disable-line" => rules_path("test-no-retries", "fixture", name),
            "local-playwright" | "local-playwright-default" => {
                rules_path("test-no-retries", "fixture", "local-playwright")
            }
            "wrapped-fixtures" | "wrapped-fixtures-configured" => {
                rules_path("test-no-retries", "fixture", "wrapped-fixtures")
            }
            _ => root.clone(),
        };
        (
            name,
            root,
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability", &cases);
}

#[test]
fn test_reliability_layers_and_registrations_check_json_snapshot() {
    let cases = ["layers", "global-names", "callback", "choices"].map(|name| {
        (
            name,
            rules_path("test-no-retries", "fixture", name),
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability_layers", &cases);
}

#[test]
fn test_no_retries_unread_config_parts_check_json_snapshot() {
    let cases = ["unread", "unread-advise", "unread-serial"].map(|name| {
        (
            name,
            rules_path("test-no-retries", "fixture", "unread"),
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability_unread", &cases);
}

#[test]
fn test_reliability_configure_and_exports_check_json_snapshot() {
    let cases = [
        "configure-and-exports",
        "configure-and-exports-advise",
        "configure-and-exports-ignore",
    ]
    .map(|name| {
        (
            name,
            rules_path("test-no-retries", "fixture", "configure-and-exports"),
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability_configure_and_exports", &cases);
}

#[test]
fn test_reliability_top_level_and_loops_check_json_snapshot() {
    let name = "top-level-and-loops-advise";
    assert_saved_fixture(
        "test_reliability_top_level_and_loops",
        &[(
            name,
            rules_path("test-no-retries", "fixture", "top-level-and-loops"),
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )],
    );
}

#[test]
fn test_no_retries_imported_projects_check_json_snapshot() {
    let cases = [
        ("listed-report", "listed"),
        ("listed-advise", "listed"),
        ("listed-ignore", "listed"),
        ("member-spread", "member-spread"),
        ("member-spread-destinations", "member-spread-destinations"),
        ("member-spread-copies", "member-spread-copies"),
        ("indigo", "indigo"),
        ("indigo-layers", "indigo"),
        ("indigo-limit", "indigo"),
        ("indigo-limit-advise", "indigo"),
        ("indigo-guards", "indigo"),
        ("imported-projects", "imported-projects"),
        ("imported-projects-advise", "imported-projects"),
        ("imported-projects-allowlist", "imported-projects-allowlist"),
        (
            "imported-projects-allowlist-advise",
            "imported-projects-allowlist",
        ),
    ]
    .map(|(name, fixture)| {
        (
            name,
            rules_path("test-no-retries", "fixture", fixture),
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability_imported_projects", &cases);
}

#[test]
fn test_no_retries_written_out_configs_check_json_snapshot() {
    assert_saved_fixture(
        "test_reliability_written_out",
        &[(
            "written-out",
            rules_path("test-no-retries", "fixture", "written-out"),
            rules_path("test-no-retries", "configs", "written-out.yml"),
        )],
    );
}

#[test]
fn test_no_retries_line_suppression_json_matches_snapshot() {
    assert_saved_fixture(
        "test_no_retries_line_suppression",
        &[(
            "retries-disable-line",
            rules_path("test-no-retries", "fixture", "retries-disable-line"),
            rules_path("test-no-retries", "configs", "retries-disable-line.yml"),
        )],
    );
}

#[test]
fn test_reliability_invalid_options_check_json_snapshot() {
    let root = rules_path("test-no-retries", "fixture", "workflow-action");
    let cases = [
        "absolute-path",
        "parent-path",
        "invalid-glob",
        "both-selectors",
        "invalid-command",
        "negative-retry-cap",
        "unknown-serial-option",
        "invalid-fixture-export",
    ]
    .map(|name| {
        (
            name,
            root.clone(),
            rules_path("test-no-retries", "configs/invalid", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability_invalid_options", &cases);
}

#[test]
fn test_reliability_rejects_invalid_scope_globs() {
    let root = rules_path("test-no-retries", "fixture", "workflow-action");
    for (name, diagnostic) in [
        ("invalid-rule-glob", "tests/[browser"),
        ("invalid-runner-glob", "tests/[browser"),
        (
            "blank-factory-glob",
            "options.files entries must be nonempty globs",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(rules_path(
                "test-no-retries",
                "configs/invalid",
                &format!("{name}.yml"),
            ))
            .args(["--format", "json"])
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{name}: {error}");
        assert!(error.contains(diagnostic), "{name}: {error}");
    }
}

#[test]
fn test_reliability_fixture_provenance_failures_check_json_snapshot() {
    let root = rules_path(
        "test-no-retries",
        "fixture",
        "playwright-provenance-failures",
    );
    let reports = assert_saved_fixture_report(
        "test_reliability_fixture_provenance",
        &[("provenance", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let result = &reports["provenance"];
    assert_eq!(result["exitCode"], 1);
    let report = &result["report"];
    assert_eq!(report["rules"], serde_json::json!([]));
    let failures = report["incomplete"].as_array().unwrap();
    assert_eq!(failures.len(), 22, "{failures:?}");
    for (spec, reason) in [
        (
            "broken",
            "fixture module `fixtures/broken.ts` could not be parsed",
        ),
        (
            "broken-alias",
            "fixture module `fixtures/broken.ts` could not be parsed",
        ),
        (
            "relay",
            "fixture module `fixtures/broken.ts` could not be parsed",
        ),
        (
            "destructured",
            "expression in fixture chain could not be traced statically",
        ),
        (
            "mutable",
            "expression in fixture chain could not be traced statically",
        ),
        (
            "mutable-broken",
            "fixture module `fixtures/broken.ts` could not be parsed",
        ),
        (
            "mixed",
            "fixture module `fixtures/broken.ts` could not be parsed",
        ),
        (
            "unresolved-factory-argument",
            "expression in fixture chain could not be traced statically",
        ),
        (
            "uncertain-wrapped-fixture",
            "fixture module `fixtures/broken-wrapper.ts` could not be parsed",
        ),
        (
            "wrapped",
            "fixture module `fixtures/broken-wrapper.ts` could not be parsed",
        ),
        (
            "wrapped-export",
            "fixture module `fixtures/broken-wrapper.ts` could not be parsed",
        ),
    ] {
        for rule in ["playwright-no-serial", "test-no-retries"] {
            assert!(
                failures.iter().any(|failure| {
                    failure["file"] == format!("tests/{spec}.spec.ts")
                        && failure["consumer"] == rule
                        && failure["message"].as_str().unwrap().contains(reason)
                }),
                "{spec} {rule}: {failures:?}"
            );
        }
    }
}

#[test]
fn uncertain_playwright_factory_check_json_snapshot() {
    let root = rules_path("test-no-retries", "fixture", "uncertain-factory");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "uncertain_playwright_factory",
        &[("uncertain", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["uncertain"]["report"];
    assert_eq!(reports["uncertain"]["exitCode"], 1);
    assert!(report["rules"].as_array().unwrap().is_empty());
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 2);
    assert!(incomplete.iter().all(|entry| {
        entry["consumer"] == "test-no-retries"
            && entry["message"]
                .as_str()
                .unwrap()
                .contains("local factory return could not be traced statically")
    }));
}

#[test]
fn uncertain_star_playwright_factory_check_json_snapshot() {
    let root = rules_path("test-no-retries", "fixture", "uncertain-star-factory");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "uncertain_star_playwright_factory",
        &[
            ("uncertain", root.clone(), root.join(".no-mistakes.yml")),
            ("configured", root.clone(), root.join("configured.yml")),
        ],
        &[],
        &[],
    );
    let report = &reports["uncertain"]["report"];
    assert_eq!(reports["uncertain"]["exitCode"], 1);
    assert!(report["rules"].as_array().unwrap().is_empty());
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1);
    assert!(incomplete[0]["message"]
        .as_str()
        .unwrap()
        .contains("expression in fixture chain could not be traced statically"));
    assert_eq!(reports["configured"]["exitCode"], 0);
    assert!(reports["configured"]["report"]["incomplete"].is_null());
}

#[test]
fn uncertain_playwright_receiver_check_json_snapshot() {
    let root = rules_path("test-no-retries", "fixture", "review-uncertain-binding");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "uncertain_playwright_receiver",
        &[("configured", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["configured"]["report"];
    assert_eq!(reports["configured"]["exitCode"], 1);
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 4);
    assert!(rules.iter().all(|entry| {
        entry["file"] == "tests/local.spec.mts" && matches!(entry["line"].as_u64(), Some(10 | 13))
    }));
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 5);
}

#[test]
fn playwright_provenance_edge_coverage_check_json_snapshot() {
    let root = rules_path("test-no-retries", "fixture", "playwright-provenance-edges");
    let reports = assert_saved_fixture_report(
        "playwright_provenance_edge_coverage",
        &[("edges", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let result = &reports["edges"];
    assert_eq!(result["exitCode"], 1);
    let report = &result["report"];
    assert!(report["rules"].as_array().unwrap().is_empty());
    let failures = report["incomplete"].as_array().unwrap();
    assert_eq!(failures.len(), 4, "{failures:?}");
    for (spec, reason) in [
        (
            "star-cycle",
            "fixture module `fixtures/broken-wrapper.ts` could not be parsed",
        ),
        (
            "unresolved-wrapper",
            "fixture wrapper return could not be traced statically",
        ),
    ] {
        for rule in ["playwright-no-serial", "test-no-retries"] {
            assert!(
                failures.iter().any(|failure| {
                    failure["file"] == format!("tests/{spec}.spec.ts")
                        && failure["consumer"] == rule
                        && failure["message"].as_str().unwrap().contains(reason)
                }),
                "{spec} {rule}: {failures:?}"
            );
        }
    }
}

#[test]
fn test_reliability_sparse_check_json_snapshot() {
    let saved = rules_path("test-no-retries", "fixture", "audit");
    let fixture = crate::git_tracked_rule::materialize_tracked(&saved);
    let root = fixture.path();
    crate::git_tracked_rule::git(root, &["update-index", "--skip-worktree", "legacy.spec.ts"]);
    std::fs::remove_file(root.join("legacy.spec.ts")).unwrap();
    assert_saved_fixture(
        "test_reliability_sparse",
        &[(
            "sparse",
            root.to_owned(),
            rules_path("test-no-retries", "configs", "audit-sparse.yml"),
        )],
    );
}

#[test]
fn test_reliability_exclusions_check_json_snapshot() {
    let saved = rules_path("test-no-retries", "fixture", "audit");
    let full = crate::git_tracked_rule::materialize_tracked(&saved);
    let sparse = crate::git_tracked_rule::materialize_tracked(&saved);
    crate::git_tracked_rule::git(
        sparse.path(),
        &["update-index", "--skip-worktree", "legacy.spec.ts"],
    );
    std::fs::remove_file(sparse.path().join("legacy.spec.ts")).unwrap();
    for (name, fixture) in [
        ("test_reliability_full_scope", full),
        ("test_reliability_sparse_scope", sparse),
    ] {
        let cases = [
            "exclude",
            "include",
            "unrelated",
            "project-exclude",
            "project-include",
        ]
        .map(|case| {
            (
                case,
                fixture.path().to_owned(),
                rules_path("test-no-retries", "configs", &format!("audit-{case}.yml")),
            )
        });
        assert_saved_fixture(name, &cases);
    }
}

#[test]
fn bun_retry_defaults_follow_selected_registrations() {
    let cases = [
        ("bun", "bun", "bun"),
        ("bun-advise", "bun", "bun-advise"),
        ("bun-ignore", "bun", "bun-ignore"),
        ("bun-project", "bun", "bun-project"),
        ("bun-review", "bun-review", "bun"),
        ("bun-clean", "bun-clean", "bun"),
        ("bun-uncertain", "bun-uncertain", "bun"),
    ]
    .map(|(name, fixture, config)| {
        (
            name,
            rules_path("test-no-retries", "fixture", fixture),
            rules_path("test-no-retries", "configs", &format!("{config}.yml")),
        )
    });
    assert_saved_fixture("test_no_retries_bun", &cases);
}

#[test]
fn test_no_retries_same_file_constants() {
    let cases = ["constants-repro", "constants"].map(|name| {
        (
            name,
            rules_path("test-no-retries", "fixture", "constants"),
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability_constants", &cases);
}

#[test]
fn test_no_retries_constant_values() {
    let cases = [
        "values-error",
        "values-advise",
        "values-ignore",
        "values-limit",
    ]
    .map(|name| {
        (
            name,
            rules_path("test-no-retries", "fixture", "values"),
            rules_path("test-no-retries", "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("test_reliability_values", &cases);
}
