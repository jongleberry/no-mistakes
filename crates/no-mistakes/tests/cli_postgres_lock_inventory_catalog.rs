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
