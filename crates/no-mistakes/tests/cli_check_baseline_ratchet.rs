use serde_json::{json, Value};
#[path = "cli_check_baseline_ratchet/required_predicate_owners.rs"]
mod required_predicate_owners;
#[path = "cli_check_baseline_ratchet/shape_builder.rs"]
mod shape_builder;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn fixture(case: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline")
        .join(case)
}

fn invoke(root: &Path, format: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--jobs", "2", "--profile", "ci", "--root"])
        .arg(root)
        .args(["--format", format])
        .args(args)
        .output()
        .expect("run check")
}

fn check(root: &Path, args: &[&str]) -> (i32, Value) {
    let output = invoke(root, "json", args);
    let report = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    (output.status.code().unwrap(), report)
}

#[test]
fn baseline_ratchet_check_json_snapshot() {
    let root = fixture("current");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet",
        &[
            ("ratchet", root.clone(), PathBuf::new()),
            ("legacy", root.clone(), root.join("legacy.yml")),
            ("low_members", fixture("low-member"), PathBuf::new()),
        ],
        &[],
        &[],
    );
    let report = &reports["ratchet"]["report"];
    assert_eq!(report["rules"], json!([]), "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"],
        json!({"new": 9, "baselined": 5, "exempted": 3, "stale": 10}),
        "{report}"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"]["unproven-query"],
        json!({"new": 9, "baselined": 8, "exempted": 2, "stale": 6}),
        "{report}"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:no-empty-or-comments-only-files"],
        json!({"new": 2, "baselined": 1, "exempted": 1, "stale": 1}),
        "{report}"
    );
    let legacy = &reports["legacy"]["report"];
    assert!(legacy.get("baselineRatchet").is_none());
    assert_eq!(
        report["unprovenMemberQuerySites"],
        legacy["unprovenMemberQuerySites"]
    );
}

#[test]
fn baseline_ratchet_write_creates_and_prunes_without_accepting_new_debt() {
    let old = super::saved_fixture::materialize_path(&fixture("initial"));
    let initial_path = old.path().join(".no-mistakes/.baseline.json");
    let missing = invoke(old.path(), "json", &[]);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr)
        .contains("check baseline `.no-mistakes/.baseline.json` is missing"));
    let (status, report) = check(old.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(check(old.path(), &[]).0, 0);
    let expected = fixture("current").join(".no-mistakes/.baseline.json");
    assert_eq!(fs::read(initial_path).unwrap(), fs::read(expected).unwrap());

    let current = super::saved_fixture::materialize_path(&fixture("current"));
    let (status, report) = check(current.path(), &["--write-baseline"]);
    assert_eq!(status, 1, "{report}");
    let (_, refreshed) = check(current.path(), &[]);
    assert_eq!(refreshed["baselineRatchet"]["stale"], json!([]));
    assert_eq!(
        refreshed["baselineRatchet"]["new"],
        report["baselineRatchet"]["new"]
    );
    assert!(!refreshed["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn baseline_ratchet_preserves_low_effort_uncertainty_from_multiple_consumers() {
    let (status, report) = check(&fixture("low"), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"]["unanalyzable"]["new"], 3,
        "{report}"
    );
    assert_eq!(report["rules"], json!([]), "{report}");
}

#[test]
fn baseline_ratchet_reports_sql_looking_member_calls_in_low_only_scope() {
    let (status, report) = check(&fixture("low-member"), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(report["rules"], json!([]), "{report}");
    let mut lines = Vec::new();
    for site in report["baselineRatchet"]["new"].as_array().unwrap() {
        assert_eq!(site["kind"], "unproven-query", "{report}");
        assert_eq!(site["file"], "src/client.ts", "{report}");
        lines.push(site["line"].as_u64().unwrap());
    }
    lines.sort_unstable();
    assert_eq!(lines, [4, 5, 7, 12, 13, 21, 23, 28], "{report}");
}

#[test]
fn baseline_ratchet_preserves_entries_when_no_checks_run() {
    let current = super::saved_fixture::materialize_path(&fixture("current"));
    let path = current.path().join(".no-mistakes/.baseline.json");
    let original = fs::read(&path).unwrap();
    let config = ["--config", "baseline-without-checks.yml"];
    let (status, report) = check(current.path(), &config);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["new"], json!([]));
    assert_eq!(report["baselineRatchet"]["stale"], json!([]));

    let output = invoke(
        current.path(),
        "json",
        &[
            "--config",
            "baseline-without-checks.yml",
            "--write-baseline",
        ],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("cannot write the check baseline without enabled checks"));
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn baseline_ratchet_advisory_only_refresh_preserves_sql_entries() {
    let current = super::saved_fixture::materialize_path(&fixture("current"));
    let path = current.path().join(".no-mistakes/.baseline.json");
    let sql_entries = || {
        let document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        document["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| {
                matches!(
                    entry["kind"].as_str(),
                    Some("unanalyzable" | "unproven-query")
                )
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let original = sql_entries();
    let config = "baseline-advisory-only.yml";
    let (_, report) = check(current.path(), &["--config", config]);
    let stale = report["baselineRatchet"]["stale"].as_array().unwrap();
    assert_eq!(stale.len(), 1, "{report}");
    assert_eq!(stale[0]["kind"], "advisory:no-empty-or-comments-only-files");
    let (status, refreshed) = check(current.path(), &["--config", config, "--write-baseline"]);
    assert_eq!(status, 1, "{refreshed}");
    assert_eq!(refreshed["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(refreshed["baselineRatchet"]["stale"], json!([]));
    assert!(!original.is_empty());
    assert_eq!(sql_entries(), original);
}

#[test]
fn baseline_ratchet_rejects_staged_deletion_with_normalized_path() {
    use super::git_tracked_rule::{git, materialize_tracked};
    let current = materialize_tracked(&fixture("current"));
    let root = current.path();
    git(
        root,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "Track fixture baseline",
        ],
    );
    let baseline = root.join(".no-mistakes/.baseline.json");
    fs::remove_file(&baseline).unwrap();
    for stage in [false, true] {
        if stage {
            git(root, &["add", "-u", "--", ".no-mistakes/.baseline.json"]);
        }
        let output = invoke(
            root,
            "json",
            &[
                "--config",
                "baseline-without-checks.yml",
                "--write-baseline",
            ],
        );
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr)
            .contains("restore the tracked check baseline before rewriting it"));
        assert!(!baseline.exists());
    }
}

#[test]
fn baseline_ratchet_gates_shared_sql_gaps_and_preserves_definite_violations() {
    let (status, report) = check(&fixture("shared"), &[]);
    assert_eq!(status, 1, "{report}");
    let new = report["baselineRatchet"]["new"].as_array().unwrap();
    let sites: Vec<_> = new
        .iter()
        .map(|site| {
            (
                site["file"].as_str().unwrap(),
                site["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        sites,
        [
            ("db/migration.sql", 1),
            ("src/append.ts", 6),
            ("src/copy.ts", 5),
            ("src/locks.ts", 3),
            ("src/low-columns.ts", 4),
            ("src/low-uuid.ts", 4),
            ("src/queries.py", 4),
            ("src/queries.py", 5),
            ("src/queries.rs", 2),
            ("src/queries.rs", 3),
        ],
        "{report}"
    );
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{report}");
    assert_eq!(rules[0]["rule"], "postgres-lock-ordering");
    assert_eq!(rules[0]["line"], 4);
    assert_eq!(report["advisories"], json!([]), "{report}");
    let exempted = report["baselineRatchet"]["exempted"].as_array().unwrap();
    assert_eq!(exempted.len(), 2, "{report}");
    assert_eq!(exempted[0]["file"], "src/queries.py");
    assert_eq!(exempted[0]["line"], 6);
    assert_eq!(exempted[1]["file"], "src/queries.rs");
    assert_eq!(exempted[1]["line"], 5);
}

#[path = "cli_check_baseline_ratchet/native_occurrences.rs"]
mod native_occurrences;

#[path = "cli_check_baseline_ratchet/native_rule_scopes.rs"]
mod native_rule_scopes;
#[path = "cli_check_baseline_ratchet/sql_advisories.rs"]
mod sql_advisories;

#[test]
fn baseline_ratchet_rejects_invalid_paths_and_documents_before_writing() {
    let root = fixture("errors");
    for (config, error) in [
        ("invalid.yml", "duplicate check baseline entry"),
        (
            "unknown-version.yml",
            "unsupported check baseline version 2",
        ),
        ("unknown-kind.yml", "unknown check baseline kind"),
        ("empty-advisory-kind.yml", "unknown check baseline kind"),
        (
            "short-fingerprint.yml",
            "invalid check baseline fingerprint",
        ),
        (
            "uppercase-fingerprint.yml",
            "invalid check baseline fingerprint",
        ),
        ("zero-count.yml", "check baseline count must be positive"),
        (
            "noncanonical-entry.yml",
            "check baseline entry file must be normalized",
        ),
        (
            "escaping-entry.yml",
            "must be a non-empty repository-relative path",
        ),
        ("malformed.yml", "read check baseline `malformed.json`"),
        (
            "escaping.yml",
            "must be a non-empty repository-relative path",
        ),
        ("none.yml", "requires baselineRatchet"),
        ("directory.yml", "must be a regular file"),
        ("file-parent.yml", "inspect baseline path"),
        (
            "config-fragment.yml",
            "baselineRatchet destination must be outside config discovery",
        ),
        (
            "config-destination.yml",
            "baselineRatchet destination must be outside config discovery",
        ),
        (
            "git-metadata.yml",
            "baseline destination must be outside Git metadata",
        ),
    ] {
        let output = invoke(&root, "json", &["--config", config, "--write-baseline"]);
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(error), "{stderr}");
    }
}

#[cfg(unix)]
#[test]
fn baseline_ratchet_rejects_a_symlink_to_a_file_outside_the_root() {
    let root = fixture("errors");
    let output = invoke(
        &root,
        "json",
        &["--config", "outside-symlink.yml", "--write-baseline"],
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("baseline file must stay inside the repository"),
        "{stderr}"
    );
}

#[test]
fn baseline_ratchet_path_and_text_formats_show_failing_sites() {
    let root = fixture("current");
    for format in ["paths", "human", "md"] {
        let output = invoke(&root, format, &[]);
        assert_eq!(output.status.code(), Some(1));
        let out = String::from_utf8(output.stdout).unwrap();
        assert!(out.contains("src/orders.ts:11"), "{out}");
        if format != "paths" {
            assert!(out.contains("New unanalyzable at"), "{out}");
            assert!(out.contains("Stale unproven-query in"), "{out}");
        }
    }
    let fixture = super::saved_fixture::materialize_path(&fixture("initial"));
    let output = invoke(fixture.path(), "human", &["--write-baseline"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout)
        .contains("Updated check baseline .no-mistakes/.baseline.json"));
}

#[test]
fn baseline_ratchet_refresh_preserves_disabled_sql_profiles() {
    let fixture = super::saved_fixture::materialize_path(&fixture("profile-coverage"));
    let root = fixture.path();
    let (_, initialized) = check(root, &["--write-baseline"]);
    let baseline = &initialized["baselineRatchet"];
    for kind in ["unanalyzable", "unproven-query"] {
        assert_eq!(baseline["counts"][kind]["baselined"], 2, "{baseline}");
    }

    fs::remove_file(root.join("src/first.ts")).unwrap();
    let args = ["--config", "first-only.yml"];
    let (status, report) = check(root, &args);
    assert_eq!(status, 1, "{report}");
    let stale = report["baselineRatchet"]["stale"].as_array().unwrap();
    assert_eq!(stale.len(), 2, "{report}");
    assert!(
        stale.iter().all(|entry| entry["file"] == "src/first.ts"),
        "{report}"
    );

    let (status, report) = check(root, &[args[0], args[1], "--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let (status, report) = check(root, &[]);
    assert_eq!(status, 0, "{report}");
    for kind in ["unanalyzable", "unproven-query"] {
        assert_eq!(
            report["baselineRatchet"]["counts"][kind]["baselined"], 1,
            "{report}"
        );
    }
}

#[test]
fn baseline_ratchet_records_lock_ordering_parse_failures_once() {
    let root = fixture("lock-only");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_lock_ordering",
        &[
            ("ratchet", root.clone(), PathBuf::new()),
            ("legacy", root.clone(), root.join("legacy.yml")),
        ],
        &[],
        &[],
    );
    let ratchet = &reports["ratchet"]["report"];
    assert_eq!(ratchet["rules"], json!([]), "{ratchet}");
    let pending = ratchet["baselineRatchet"]["new"].as_array().unwrap();
    assert_eq!(pending.len(), 1, "{ratchet}");
    assert_eq!(pending[0]["kind"], "unanalyzable", "{ratchet}");
    assert_eq!(pending[0]["line"], 3, "{ratchet}");
    let legacy = &reports["legacy"]["report"];
    assert_eq!(legacy["rules"][0]["target"], "unparseable", "{legacy}");
}

#[test]
fn baseline_ratchet_advisory_identity_ignores_the_line_directive() {
    let root = fixture("advisory-format");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_advisory_format",
        &[("advisory", root, PathBuf::new())],
        &[],
        &[],
    );
    let baseline = &reports["advisory"]["report"]["baselineRatchet"];
    let new = &baseline["new"][0];
    let exempt = &baseline["exempted"][0];
    assert_eq!(new["line"], 1, "{baseline}");
    assert_eq!(exempt["line"], 2, "{baseline}");
    assert_eq!(new["fingerprint"], exempt["fingerprint"], "{baseline}");
}

#[test]
fn baseline_ratchet_prunes_resolved_catalog_advisory() {
    let root = super::saved_fixture::materialize_path(&fixture("catalog-advisory"));
    let (status, initial) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    let kind = "advisory:postgres-redundant-index";
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 1,
        "{initial}"
    );

    let catalog = root.path().join("schema.json");
    fs::copy(root.path().join("resolved.json"), &catalog).unwrap();
    let (status, report) = check(root.path(), &["--config", "without-advice.yml"]);
    assert_eq!(status, 0, "{report}");
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");

    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"][kind]["stale"], 1,
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["stale"][0]["file"], "schema.json");

    let (status, report) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    let baseline: Value =
        serde_json::from_slice(&fs::read(root.path().join(".no-mistakes-baseline.json")).unwrap())
            .unwrap();
    assert_eq!(baseline["entries"], json!([]));

    fs::copy(fixture("catalog-advisory").join("schema.json"), &catalog).unwrap();
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(
        report["baselineRatchet"]["counts"][kind]["new"], 1,
        "{report}"
    );
}

#[test]
fn baseline_ratchet_audit_consumes_composition_exemption() {
    let root = fixture("suppressed-composition");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "baseline_ratchet_suppressed_composition",
        &[("composition", root, PathBuf::new())],
        &[],
        &[],
    );
    let report = &reports["composition"]["report"];
    assert_eq!(report["rules"], json!([]), "{report}");
    assert_eq!(
        report["baselineRatchet"]["exempted"][0]["exemption"], "Consumer verifies composed SQL.",
        "{report}"
    );
}

#[test]
fn baseline_ratchet_recovers_text_alternatives_for_unproven_member_calls() {
    let root = fixture("unproven-text-alternatives");
    let (status, report) = check(&root, &[]);
    assert_eq!(status, 1, "{report}");
    let pending = report["baselineRatchet"]["new"].as_array().unwrap();
    assert_eq!(pending.len(), 3, "{report}");
    assert_eq!(pending[2]["line"], 12, "{report}");
    assert!(pending.iter().all(|site| site["kind"] == "unproven-query"));
}

#[test]
fn baseline_ratchet_counts_imported_sql_advisory_owner_calls() {
    let root = super::saved_fixture::materialize_path(&fixture("shape-policy-helper-owners"));
    let (status, initial) = check(root.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{initial}");
    let kind = "advisory:postgres-sql-shape-policy";
    assert_eq!(initial["advisories"].as_array().unwrap().len(), 1);
    assert_eq!(
        initial["baselineRatchet"]["counts"][kind]["baselined"], 2,
        "{initial}"
    );

    fs::copy(
        root.path().join("replacement/queries.ts"),
        root.path().join("src/queries.ts"),
    )
    .unwrap();
    let (status, report) = check(root.path(), &[]);
    assert_eq!(status, 1, "{report}");
    assert_eq!(report["advisories"].as_array().unwrap().len(), 1);
    assert_eq!(
        report["baselineRatchet"]["counts"][kind]["new"], 1,
        "{report}"
    );
    assert_eq!(report["baselineRatchet"]["stale"], json!([]), "{report}");
}

#[cfg(unix)]
#[path = "cli_check_baseline_ratchet/paths_output.rs"]
mod paths_output;

#[path = "cli_check_baseline_ratchet/held_review.rs"]
mod held_review;

#[path = "cli_check_baseline_ratchet/producer_coverage.rs"]
mod producer_coverage;
