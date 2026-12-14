use super::super::saved_fixture::materialize_path;
use super::*;

const FILE: &str = ".sites.jsonl";

fn data(name: &str) -> PathBuf {
    fixture("json-lines-data").join(name)
}

fn write_sites(omit: &[&str]) -> tempfile::TempDir {
    let dir = materialize_path(&fixture("json-lines"));
    for file in omit {
        fs::remove_file(dir.path().join("src").join(file)).unwrap();
    }
    let (status, report) = check(dir.path(), &["--write-baseline"]);
    assert_eq!(status, 0, "{report}");
    dir
}

fn merge(left: &Path, base: &Path, right: &Path) -> Output {
    Command::new("git")
        .args(["merge-file", "-p"])
        .args([left, base, right])
        .output()
        .unwrap()
}

#[test]
fn independent_insertions_and_removals_merge_but_competing_counts_conflict() {
    let base = write_sites(&["amber.ts", "cedar.ts"]);
    let left = write_sites(&["cedar.ts"]);
    let right = write_sites(&["amber.ts"]);
    let full = write_sites(&[]);
    let base = base.path().join(FILE);
    let full = full.path().join(FILE);
    for (ancestor, expected) in [(&base, &full), (&full, &base)] {
        let result = merge(&left.path().join(FILE), ancestor, &right.path().join(FILE));
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, fs::read(expected).unwrap());
    }
    let result = merge(&data("two.jsonl"), &base, &data("three.jsonl"));
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stdout).contains("<<<<<<<"));
}

#[test]
fn moved_document_keeps_existing_limits_and_prunes_stale_entries() {
    let saved = materialize_path(&fixture("json-lines"));
    let root = saved.path();
    let path = root.join(FILE);
    fs::copy(data("legacy.json"), &path).unwrap();
    let previous = check(root, &[]);
    assert_eq!(previous.0, 0);
    assert_eq!(check(root, &["--write-baseline"]).0, 0);
    assert_eq!(check(root, &[]), previous);
    let full = fs::read(&path).unwrap();
    assert!(full.starts_with(b"{\"version\":2}\n"));
    fs::remove_file(root.join("src/amber.ts")).unwrap();
    assert_eq!(check(root, &["--write-baseline"]).0, 0);
    fs::copy(
        fixture("json-lines/src/amber.ts"),
        root.join("src/amber.ts"),
    )
    .unwrap();
    assert_eq!(check(root, &["--write-baseline"]).0, 1);
    assert_ne!(fs::read(&path).unwrap(), full);
    assert_eq!(check(root, &["--write-baseline", "--allow-growth"]).0, 0);
    assert_eq!(fs::read(&path).unwrap(), full);
}

#[test]
fn invalid_lines_are_never_overwritten() {
    let saved = materialize_path(&fixture("json-lines"));
    let path = saved.path().join(FILE);
    for name in ["version", "array", "blank", "duplicate", "bad", "header"] {
        let source = data(&format!("{name}.jsonl"));
        fs::copy(&source, &path).unwrap();
        let output = invoke(
            saved.path(),
            "json",
            &["--write-baseline", "--allow-growth"],
        );
        assert!(!output.status.success(), "{name}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("read check baseline"),
            "{output:?}"
        );
        assert_eq!(fs::read(&path).unwrap(), fs::read(source).unwrap());
    }
}

#[test]
fn unchecked_sql_owner_survives_until_covered() {
    let saved = materialize_path(&fixture(
        "partial-coverage-preservation/imported-advisory-owner",
    ));
    let root = saved.path();
    let path = root.join(".no-mistakes-baseline.jsonl");
    let refresh = |config| {
        let (status, report) = check(root, &["--config", config, "--write-baseline"]);
        assert_eq!(status, 0, "{report}");
        fs::read_to_string(&path).unwrap()
    };
    let original = refresh("lines.yml");
    assert!(original.contains("sql-advisory-owner:src/caller.ts"));
    fs::copy(
        root.join("replacement/caller.ts"),
        root.join("src/caller.ts"),
    )
    .unwrap();
    assert_eq!(refresh("excluded-lines.yml"), original);
    assert_eq!(refresh("lines.yml"), "{\"version\":2}\n");
    assert_eq!(check(root, &["--config", "lines.yml"]).0, 0);
}

#[test]
fn profile_and_count_edits_cannot_silently_combine_on_one_site() {
    let versions = ["growth.json", "original.json", "scope.json"].map(data);
    let [left, base, right] = &versions;
    // With separate field lines Git accepts a larger count for a different scope.
    let legacy = merge(left, base, right);
    assert!(legacy.status.success(), "{legacy:?}");
    let combined: Value = serde_json::from_slice(&legacy.stdout).unwrap();
    assert_eq!(combined["entries"][0]["count"], 2);
    let scope: Value = serde_json::from_slice(&fs::read(right).unwrap()).unwrap();
    assert_eq!(
        combined["entries"][0]["analysisProfiles"],
        scope["entries"][0]["analysisProfiles"]
    );

    let converted = versions.map(|source| {
        let saved = materialize_path(&fixture("json-lines"));
        fs::copy(source, saved.path().join(FILE)).unwrap();
        let (status, report) = check(saved.path(), &["--write-baseline"]);
        assert_eq!(status, 1, "{report}");
        saved
    });
    let [left, base, right] = converted.each_ref().map(|dir| dir.path().join(FILE));
    let result = merge(&left, &base, &right);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
}
