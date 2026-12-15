use super::resolve_lcov_files;
use crate::test_support::materialize_saved_fixture;
use std::path::Path;

fn lcov_globs_fixture() -> tempfile::TempDir {
    let saved = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/lcov-globs-base");
    let repo = materialize_saved_fixture(&saved);
    std::fs::rename(
        repo.path().join(".gitignore.fixture"),
        repo.path().join(".gitignore"),
    )
    .unwrap();
    repo
}

#[test]
fn resolves_globs_across_hidden_gitignored_and_nested_directories_with_dedup() {
    let repo = lcov_globs_fixture();
    let root = repo.path();
    let canonical_root = root.canonicalize().unwrap();

    let nested = resolve_lcov_files(
        root,
        &canonical_root,
        &[
            "coverage/shard-1/report.lcov".to_owned(),
            "coverage/**/report.lcov".to_owned(),
        ],
    )
    .unwrap();
    let rels: Vec<_> = nested.iter().map(|(rel, _)| rel.as_str()).collect();
    assert_eq!(
        rels,
        vec![
            "coverage/report.lcov",
            "coverage/shard-1/report.lcov",
            "coverage/shard-2/report.lcov",
        ]
    );

    let hidden =
        resolve_lcov_files(root, &canonical_root, &[".tmp-lcov/*.info".to_owned()]).unwrap();
    let hidden_rels: Vec<_> = hidden.iter().map(|(rel, _)| rel.as_str()).collect();
    assert_eq!(hidden_rels, vec![".tmp-lcov/a.info", ".tmp-lcov/b.info"]);

    let shallow =
        resolve_lcov_files(root, &canonical_root, &["coverage/*.lcov".to_owned()]).unwrap();
    let shallow_rels: Vec<_> = shallow.iter().map(|(rel, _)| rel.as_str()).collect();
    assert_eq!(shallow_rels, vec!["coverage/report.lcov"]);

    let braced = resolve_lcov_files(
        root,
        &canonical_root,
        &["coverage/{shard-1,shard-2}/report.lcov".to_owned()],
    )
    .unwrap();
    let braced_rels: Vec<_> = braced.iter().map(|(rel, _)| rel.as_str()).collect();
    assert_eq!(
        braced_rels,
        vec![
            "coverage/shard-1/report.lcov",
            "coverage/shard-2/report.lcov",
        ]
    );

    let literal_brackets = resolve_lcov_files(
        root,
        &canonical_root,
        &["coverage/brackets/report[1].lcov".to_owned()],
    )
    .unwrap();
    let bracket_rels: Vec<_> = literal_brackets
        .iter()
        .map(|(rel, _)| rel.as_str())
        .collect();
    assert_eq!(bracket_rels, vec!["coverage/brackets/report[1].lcov"]);
}

#[test]
fn zero_match_empty_only_and_missing_static_base_fail_closed() {
    let repo = lcov_globs_fixture();
    let root = repo.path();
    let canonical_root = root.canonicalize().unwrap();

    for pattern in ["coverage/missing-*.info", "missing-dir/*.info"] {
        let error = resolve_lcov_files(root, &canonical_root, &[pattern.to_owned()])
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            format!("coverage-patch: LCOV report glob {pattern} matched no files")
        );
    }

    let empty_error = resolve_lcov_files(
        root,
        &canonical_root,
        &[
            "coverage/**/report.lcov".to_owned(),
            "coverage/empty-only/*.info".to_owned(),
        ],
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        empty_error,
        "coverage-patch: LCOV report glob coverage/empty-only/*.info matched only empty files"
    );
}

#[cfg(unix)]
#[test]
fn rejects_globs_whose_base_or_matched_symlink_escapes_or_breaks() {
    use std::os::unix::fs::symlink;

    let repo = lcov_globs_fixture();
    let external = lcov_globs_fixture();
    let root = repo.path();
    let canonical_root = root.canonicalize().unwrap();

    symlink(
        external.path().join("coverage"),
        root.join("outside_coverage"),
    )
    .unwrap();
    let err_prefix = resolve_lcov_files(
        root,
        &canonical_root,
        &["outside_coverage/*.lcov".to_owned()],
    )
    .unwrap_err()
    .to_string();
    assert_eq!(
        err_prefix,
        "coverage-patch: LCOV report outside_coverage/*.lcov is missing or outside the repository"
    );

    symlink(
        external.path().join("coverage/report.lcov"),
        root.join("coverage/escaped.lcov"),
    )
    .unwrap();
    let err_file = resolve_lcov_files(root, &canonical_root, &["coverage/*.lcov".to_owned()])
        .unwrap_err()
        .to_string();
    assert_eq!(
        err_file,
        "coverage-patch: LCOV report coverage/escaped.lcov is outside the repository"
    );
    std::fs::remove_file(root.join("coverage/escaped.lcov")).unwrap();

    symlink(
        external.path().join("does-not-exist.lcov"),
        root.join("coverage/broken.lcov"),
    )
    .unwrap();
    let err_broken = resolve_lcov_files(root, &canonical_root, &["coverage/*.lcov".to_owned()])
        .unwrap_err()
        .to_string();
    assert_eq!(
        err_broken,
        "coverage-patch: LCOV report coverage/broken.lcov is missing or outside the repository"
    );
}
