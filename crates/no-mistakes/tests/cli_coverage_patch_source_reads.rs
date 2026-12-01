use super::check_json_snapshot::rules_path;
use git2::{IndexAddOption, Repository, Signature};
use std::path::Path;
use std::process::Command;

fn source_reads(root: &Path, config: &str) -> (i32, u64) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(root)
        .args(["--jobs", "1", "--lock-timeout", "0", "--verbose-timings"])
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(root.join(config))
        .args(["--format", "json"])
        .output()
        .expect("run check");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reads = stderr
        .lines()
        .find_map(|line| line.strip_prefix("[work] source.reads: "))
        .unwrap_or_else(|| panic!("no source.reads counter: {stderr}"))
        .parse()
        .expect("numeric counter");
    (output.status.code().unwrap_or(-1), reads)
}

#[test]
fn coverage_patch_reads_only_changed_files_of_a_large_include_set() {
    let base = rules_path("coverage-patch", "many-files", "base");
    let patch = rules_path("coverage-patch", "many-files", "patch");
    let repository = super::saved_fixture::materialize_path(&base);
    let root = repository.path();
    let git = Repository::init(root).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(Some("HEAD"), &author, &author, "base", &tree, &[])
        .unwrap();
    std::fs::copy(patch.join("src/changed.ts"), root.join("src/changed.ts")).unwrap();

    let (wide_exit, wide) = source_reads(root, "config.yml");
    let (narrow_exit, narrow) = source_reads(root, "single.yml");
    assert_eq!((wide_exit, narrow_exit), (1, 1));
    assert_eq!(
        wide, narrow,
        "reads must not grow with the 41 files the include matches"
    );
}
