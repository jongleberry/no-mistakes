use crate::saved_fixture;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const DEFAULT: &str = ".no-mistakes/postgres-locks.json";

fn inventory(root: &Path, jobs: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .args(["postgres", "lock-inventory", "--root"])
        .arg(root)
        .args(["--jobs", jobs, "--lock-timeout", "0"]);
    command
}

fn generate(name: &str, omit: &[&str], jobs: &str) -> tempfile::TempDir {
    let repo = saved_fixture::materialize("postgres-lock-inventory", name);
    for file in omit {
        fs::remove_file(repo.path().join(file)).unwrap();
    }
    let output = inventory(repo.path(), jobs)
        .arg("--write-baseline")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["baselineUpdated"], true);
    let read = inventory(repo.path(), jobs).output().unwrap();
    assert!(
        read.status.success(),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
    repo
}

#[test]
fn catalogs_are_sorted_deterministic_json_lines() {
    for (fixture, path) in [
        ("merge-sites", DEFAULT),
        ("baseline-unanalyzed", "baseline.json"),
    ] {
        let one = generate(fixture, &[], "1");
        let many = generate(fixture, &[], "4");
        let text = fs::read_to_string(one.path().join(path)).unwrap();
        assert_eq!(text, fs::read_to_string(many.path().join(path)).unwrap());
        assert!(text.ends_with('\n'));
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some(r#"{"version":2}"#));
        let rows: Vec<Value> = lines
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let keys: Vec<_> = rows
            .iter()
            .map(|row| row["key"].as_str().unwrap())
            .collect();
        assert!(keys.is_sorted());
        insta::assert_snapshot!(format!("catalog_{fixture}"), text);
    }
}

#[test]
fn git_merges_independent_lock_site_additions_and_removals() {
    let base = generate("merge-sites", &["dusk.sql", "amber.sql"], "1");
    let ours = generate("merge-sites", &["amber.sql"], "1");
    let theirs = generate("merge-sites", &["dusk.sql"], "1");
    let expected = generate("merge-sites", &[], "1");
    assert_merge(&ours, &base, &theirs, &expected);
    assert_merge(&ours, &expected, &theirs, &base);
}

fn assert_merge(
    ours: &tempfile::TempDir,
    base: &tempfile::TempDir,
    theirs: &tempfile::TempDir,
    expected: &tempfile::TempDir,
) {
    let merged = Command::new("git")
        .args(["merge-file", "-p"])
        .args([ours, base, theirs].map(|repo| repo.path().join(DEFAULT)))
        .output()
        .unwrap();
    assert!(
        merged.status.success(),
        "{}",
        String::from_utf8_lossy(&merged.stderr)
    );
    assert_eq!(
        merged.stdout,
        fs::read(expected.path().join(DEFAULT)).unwrap()
    );
}

#[test]
fn rejects_old_documents_on_read_and_write_without_overwriting_them() {
    let root = generate("merge-sites", &[], "1");
    let file = root.path().join(DEFAULT);
    let variants = saved_fixture::materialize("postgres-lock-inventory", "invalid-catalogs");
    for (name, reason) in [
        ("compact.json", "version 2 JSON Lines"),
        ("pretty.json", "version 2 JSON Lines"),
        ("empty.txt", "version 2 JSON Lines"),
        ("array-header.jsonl", "expected a JSON object"),
        ("array-site.jsonl", "line 2"),
        ("array-allowance.jsonl", "line 2"),
        ("mixed.jsonl", "line 2"),
        ("duplicate-header.jsonl", "line 2"),
        ("blank.jsonl", "line 3"),
    ] {
        let input = variants.path().join(name);
        fs::copy(&input, &file).unwrap();
        for write in [false, true] {
            let mut cmd = inventory(root.path(), "1");
            if write {
                cmd.arg("--write-baseline");
            }
            let output = cmd.output().unwrap();
            assert_eq!(output.status.code(), Some(2), "{name}");
            let message = String::from_utf8_lossy(&output.stderr);
            assert!(
                message.contains(DEFAULT) && message.contains(reason),
                "{name}: {message}"
            );
            if name.ends_with(".json") {
                assert!(message.contains("postgres lock-inventory --write-baseline"));
            }
            assert_eq!(fs::read(&file).unwrap(), fs::read(&input).unwrap());
        }
    }
}

#[test]
fn inventory_migrates_only_matching_generic_calls() {
    let variants = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-lock-inventory/fingerprint-lifecycle-variants");
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "fingerprint-lifecycle");
    let root = fixture.path();
    let baseline = root.join("baseline.json");
    let old = variants.join("pre-8062.jsonl");
    fs::copy(&old, &baseline).unwrap();
    let write = || {
        inventory(root, "2")
            .arg("--write-baseline")
            .output()
            .unwrap()
    };
    assert!(inventory(root, "1").output().unwrap().status.success());
    assert!(write().status.success());
    assert_eq!(
        fs::read(&baseline).unwrap(),
        fs::read(variants.join("migrated.jsonl")).unwrap()
    );
    assert!(inventory(root, "1").output().unwrap().status.success());

    fs::copy(&old, &baseline).unwrap();
    for variant in ["duplicate.ts", "changed-argument.ts", "swapped.ts"] {
        fs::copy(variants.join(variant), root.join("src/repo.ts")).unwrap();
        assert_eq!(write().status.code(), Some(2), "{variant}");
        assert_eq!(fs::read(&baseline).unwrap(), fs::read(&old).unwrap());
    }
    fs::copy(variants.join("shrunk.ts"), root.join("src/repo.ts")).unwrap();
    let stale = inventory(root, "1").output().unwrap();
    let report: Value = serde_json::from_slice(&stale.stdout).unwrap();
    assert_eq!(report["unanalyzedRemoved"].as_array().unwrap().len(), 1);
    assert!(write().status.success());

    // The plain call used to own #1 even though the generic call came first.
    fs::copy(variants.join("mixed.ts"), root.join("src/repo.ts")).unwrap();
    fs::copy(variants.join("pre-8062-mixed.jsonl"), &baseline).unwrap();
    assert!(inventory(root, "1").output().unwrap().status.success());
    assert!(write().status.success());
    assert!(inventory(root, "1").output().unwrap().status.success());
}

#[test]
fn inventory_migrates_only_matching_routine_sites() {
    let fixture = saved_fixture::materialize("postgres-lock-inventory", "routine-upgrade");
    let root = fixture.path();
    let sql = root.join("migrations/001.sql");
    let baseline = root.join("catalog.jsonl");
    let write = || {
        inventory(root, "2")
            .arg("--write-baseline")
            .output()
            .unwrap()
    };

    for variant in ["duplicate.sql", "changed.sql"] {
        let growth = saved_fixture::materialize("postgres-lock-inventory", "routine-upgrade");
        let path = growth.path();
        fs::copy(path.join(variant), path.join("migrations/001.sql")).unwrap();
        let check = inventory(path, "1").output().unwrap();
        let report: Value = serde_json::from_slice(&check.stdout).unwrap();
        assert_eq!(report["added"].as_array().unwrap().len(), 1, "{variant}");
        let rejected = inventory(path, "2")
            .arg("--write-baseline")
            .output()
            .unwrap();
        assert_eq!(rejected.status.code(), Some(2));
        assert_eq!(
            fs::read(path.join("catalog.jsonl")).unwrap(),
            fs::read(&baseline).unwrap()
        );
    }

    assert!(inventory(root, "1").output().unwrap().status.success());
    assert!(write().status.success());
    assert!(fs::read_to_string(&baseline)
        .unwrap()
        .contains("bad1913a68467f02790b44f6bfc5fb1b#1"));
    assert!(inventory(root, "1").output().unwrap().status.success());

    // Plain SQL owned #1 before routine prefixes were stripped.
    fs::copy(root.join("mixed.sql"), sql).unwrap();
    fs::copy(root.join("mixed.jsonl"), &baseline).unwrap();
    assert!(inventory(root, "1").output().unwrap().status.success());
    assert!(write().status.success());
    assert!(fs::read_to_string(&baseline)
        .unwrap()
        .contains("bad1913a68467f02790b44f6bfc5fb1b#2"));
    assert!(inventory(root, "1").output().unwrap().status.success());
}

#[test]
fn repeated_tests_of_unwritten_values_agree() {
    for (fixture, snapshot) in [
        ("search-length-checks", "search_length_checks"),
        ("correlated-appends", "correlated_appends"),
        ("correlated-appends-issue", "correlated_appends_issue"),
    ] {
        let repo = saved_fixture::materialize("postgres-lock-inventory", fixture);
        let report = |jobs| inventory(repo.path(), jobs).output().unwrap().stdout;
        let one = report("1");
        assert_eq!(one, report("2"));
        insta::assert_snapshot!(snapshot, String::from_utf8(one).unwrap());
    }
}

#[test]
fn fresh_fragments_and_closed_projections_keep_their_lock_sites() {
    let root = super::super::check_json_snapshot::rules_path(
        "postgres-lock-inventory",
        "fixture",
        "harbor",
    );
    let output = inventory(&root, "2").output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let sites = report["sites"].as_array().unwrap();
    assert_eq!(
        sites
            .iter()
            .map(|s| (s["file"].as_str().unwrap(), s["category"].as_str().unwrap()))
            .collect::<Vec<_>>(),
        [
            ("src/paging.ts", "for-update"),
            ("src/paging.ts", "for-share"),
            ("src/resolved.ts", "for-update")
        ]
    );
    let gaps = report["unanalyzed"].as_array().unwrap();
    assert_eq!(gaps.len(), 4);
    assert!(gaps.iter().all(|g| g["file"] == "src/opaque.ts"));
    insta::assert_snapshot!("harbor", String::from_utf8(output.stdout).unwrap());
}

#[test]
fn bounded_search_preserves_locks_and_rejects_dynamic_sql() {
    let report = |fixture| {
        let repo = saved_fixture::materialize("postgres-lock-inventory", fixture);
        let output = inventory(repo.path(), "2").output().unwrap();
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let reads = report("search");
    assert_eq!(reads["sites"], serde_json::json!([]));
    assert_eq!(reads["unanalyzed"], serde_json::json!([]));

    let locks = report("search-locks");
    // One lock before and after for lengths 0..=8, and 0+1+2+3+4 inside.
    assert_eq!(
        locks["counts"],
        serde_json::json!({
            "for-share": 9, "for-update": 9, "for-key-share": 10
        })
    );
    let gaps = locks["unanalyzed"].as_array().unwrap();
    assert_eq!(
        gaps.iter()
            .map(|gap| gap["line"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [36, 37]
    );
}

#[test]
fn paged_selects_keep_branch_locks_and_unknown_suffixes() {
    let repo = saved_fixture::materialize("postgres-lock-inventory", "paged");
    let output = inventory(repo.path(), "2").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let gaps = report["unanalyzed"].as_array().unwrap();
    assert_eq!(
        gaps.iter()
            .map(|gap| gap["line"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [41, 48]
    );
    let sites = report["sites"].as_array().unwrap();
    assert!(!sites.is_empty());
    assert!(sites
        .iter()
        .all(|site| site["line"] == 34 && site["category"] == "for-update"));
    insta::assert_snapshot!("paged", String::from_utf8(output.stdout).unwrap());
}

#[test]
fn composed_reads_keep_conditional_locks_and_unknown_fragments() {
    let repo = saved_fixture::materialize("postgres-lock-inventory", "composed-reads");
    let output = inventory(repo.path(), "2").output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let sites = report["sites"].as_array().unwrap();
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0]["category"], "for-update");
    assert_eq!(sites[0]["file"], "safety.mts");
    let gaps = report["unanalyzed"].as_array().unwrap();
    assert_eq!(gaps.len(), 5);
    assert!(gaps[..3].iter().all(|gap| gap["file"] == "escapes.mts"));
    assert!(gaps[3..].iter().all(|gap| gap["file"] == "safety.mts"));
    insta::assert_snapshot!("composed_reads", String::from_utf8(output.stdout).unwrap());
}

#[test]
fn projected_arguments_keep_possible_locks() {
    let repo = saved_fixture::materialize("postgres-lock-inventory", "projected-arguments");
    let output = inventory(repo.path(), "4").output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    insta::assert_snapshot!(
        "projected_arguments",
        String::from_utf8(output.stdout).unwrap()
    );
    assert_eq!(report["unanalyzed"], serde_json::json!([]));
    assert_eq!(report["sites"].as_array().unwrap().len(), 3);
}

#[test]
fn imported_membership_keeps_the_conditional_lock() {
    let inventory_for = |name| {
        let repo = saved_fixture::materialize("postgres-lock-inventory", name);
        inventory(repo.path(), "4").output().unwrap().stdout
    };
    let direct = inventory_for("imported-membership");
    assert_eq!(direct, inventory_for("imported-membership-field"));
    let report: Value = serde_json::from_slice(&direct).unwrap();
    assert_eq!(report["unanalyzed"], serde_json::json!([]));
    assert_eq!(report["counts"]["for-update"], 1);
    insta::assert_snapshot!("imported_membership", String::from_utf8(direct).unwrap());
}
