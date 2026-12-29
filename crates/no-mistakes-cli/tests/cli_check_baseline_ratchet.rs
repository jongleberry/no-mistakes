#[path = "cli_check_baseline_ratchet/allow_growth.rs"]
mod allow_growth;
#[path = "cli_check_baseline_ratchet/guarded_offset.rs"]
mod guarded_offset;
#[path = "cli_check_baseline_ratchet/json_lines.rs"]
mod json_lines;
#[path = "cli_check_baseline_ratchet/validation.rs"]
mod validation;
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
        json!({"new": 10, "baselined": 8, "exempted": 2, "stale": 2}),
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

include!("cli_check_baseline_ratchet/advisory_gaps.rs");

#[path = "cli_check_baseline_ratchet/native_occurrences.rs"]
mod native_occurrences;

#[path = "cli_check_baseline_ratchet/native_rule_scopes.rs"]
mod native_rule_scopes;
#[path = "cli_check_baseline_ratchet/sql_advisories.rs"]
mod sql_advisories;

include!("cli_check_baseline_ratchet/catalog_and_lock_gaps.rs");

include!("cli_check_baseline_ratchet/advisory_ownership.rs");

#[cfg(unix)]
#[path = "cli_check_baseline_ratchet/paths_output.rs"]
mod paths_output;

#[path = "cli_check_baseline_ratchet/held_review.rs"]
mod held_review;

#[path = "cli_check_baseline_ratchet/producer_coverage.rs"]
mod producer_coverage;

#[path = "cli_check_baseline_ratchet/partial_coverage.rs"]
mod partial_coverage;

#[path = "cli_check_baseline_ratchet/stable_identity.rs"]
mod stable_identity;

#[path = "cli_check_baseline_ratchet/legacy_upgrade.rs"]
mod legacy_upgrade;

#[path = "cli_check_baseline_ratchet/variable_sql.rs"]
mod variable_sql;

#[path = "cli_check_baseline_ratchet/whole_file.rs"]
mod whole_file;

#[path = "cli_check_baseline_ratchet/coverage_declarations.rs"]
mod coverage_declarations;

#[path = "cli_check_baseline_ratchet/coverage_declarations_rust.rs"]
mod coverage_declarations_rust;

include!("cli_check_baseline_ratchet/write_only_view.rs");

#[test]
fn coverage_patch_ratchets_missed_source_across_files() {
    let fixture = super::check_json_snapshot::rules_path("coverage-patch", "fixture", "aggregate");
    let repository = super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repository.path();
    for file in ["small.ts", "large.ts"] {
        fs::copy(fixture.join("patch").join(file), root.join(file)).unwrap();
    }
    let config = root.join("advisory.yml");
    let path = config.to_str().unwrap();
    let (status, written) = check(root, &["--config", path, "--write-baseline"]);
    assert_eq!(status, 0, "{written}");

    fs::copy(fixture.join("ratchet/extra.ts"), root.join("extra.ts")).unwrap();
    let (status, covered) = check(root, &["--config", path]);
    assert_eq!(status, 0, "{covered}");
    let counts =
        |report: &Value| report["baselineRatchet"]["counts"]["advisory:coverage-patch"].clone();
    assert_eq!(counts(&covered)["baselined"], 2, "{covered}");

    fs::copy(fixture.join("ratchet/small.ts"), root.join("small.ts")).unwrap();
    let (status, replaced) = check(root, &["--config", path]);
    assert_eq!(status, 1, "{replaced}");
    assert_eq!(counts(&replaced)["new"], 1, "{replaced}");
    assert_eq!(counts(&replaced)["baselined"], 1, "{replaced}");
}

#[test]
fn baseline_updated_tracks_bytes_on_repeated_writes() {
    for (case, file) in [("noop-json", ".sites.json"), ("noop-jsonl", ".sites.jsonl")] {
        let root = super::saved_fixture::materialize_path(&fixture(case));
        let path = root.path().join(file);
        // JSON starts compact but equivalent. JSONL starts absent.
        let before = fs::read(&path).ok();
        let (status, first) = check(root.path(), &["--write-baseline"]);
        assert_eq!(status, 0, "{first}");
        assert_eq!(first["baselineRatchet"]["baselineUpdated"], true);
        let written = fs::read(&path).unwrap();
        assert_ne!(before.as_ref(), Some(&written));
        let (status, second) = check(root.path(), &["--write-baseline"]);
        assert_eq!(status, 0, "{second}");
        assert_eq!(fs::read(&path).unwrap(), written);
        assert_eq!(second["baselineRatchet"]["baselineUpdated"], false);
        insta::assert_snapshot!(case, serde_json::to_string_pretty(&second).unwrap());
    }
}

#[test]
fn filter_only_msbuild_failure_preserves_baseline_and_annotation_severity() {
    let saved = super::saved_fixture::materialize_path(&fixture("filter-evaluation"));
    let root = saved.path();
    let config = ["--config", "filter-evaluation.yml"];
    let (code, initial) = check(root, &[config[0], config[1], "--write-baseline"]);
    assert_eq!(code, 0, "{initial}");
    assert_eq!(initial["incomplete"][0]["consumer"], "dotnet-test-filter");
    assert_eq!(initial["baselineRatchet"]["baselineUpdated"], true);

    let github = invoke(root, "github", &config);
    let lines = String::from_utf8(github.stdout).unwrap();
    assert!(github.status.success(), "{lines}");
    assert!(
        lines
            .lines()
            .any(|line| line.starts_with("::warning ")
                && line.contains("title=dotnet-test-filter::")),
        "{lines}"
    );
    assert!(!lines.contains("::error"), "{lines}");

    let source = root.join("src/chart.ts");
    let parked = root.join("chart.saved");
    fs::rename(&source, &parked).unwrap();
    let (code, stale) = check(root, &config);
    assert_eq!(code, 1, "{stale}");
    assert_eq!(
        stale["baselineRatchet"]["stale"].as_array().unwrap().len(),
        1
    );
    let (code, refreshed) = check(root, &[config[0], config[1], "--write-baseline"]);
    assert_eq!(code, 0, "{refreshed}");
    fs::rename(parked, source).unwrap();
    let (code, new) = check(root, &config);
    assert_eq!(code, 1, "{new}");
    assert_eq!(new["baselineRatchet"]["new"].as_array().unwrap().len(), 1);

    let blocked = invoke(
        root,
        "json",
        &["--config", "blocking.yml", "--write-baseline"],
    );
    assert!(!blocked.status.success());
    assert!(
        String::from_utf8_lossy(&blocked.stderr).contains("cannot write the check baseline"),
        "{blocked:?}"
    );
    let github = invoke(root, "github", &["--config", "blocking.yml"]);
    let lines = String::from_utf8(github.stdout).unwrap();
    assert!(!github.status.success());
    assert!(
        lines
            .lines()
            .any(|line| line.starts_with("::error ") && line.contains("title=dotnet::")),
        "{lines}"
    );
}
#[path = "cli_check_baseline_ratchet/transfer.rs"]
mod transfer;
