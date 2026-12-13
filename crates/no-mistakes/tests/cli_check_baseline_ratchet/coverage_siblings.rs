use super::{check, copy_sources, counts, fs};

#[test]
fn coverage_patch_sibling_declarations_check_json_snapshot() {
    let fixture = super::super::super::check_json_snapshot::rules_path(
        "coverage-patch",
        "fixture",
        "advisory-declarations",
    );
    let repo =
        super::super::super::cli_snapshot_coverage_patch::committed_base(&fixture.join("base"));
    let root = repo.path();
    let siblings = fixture.join("siblings");
    copy_sources(&siblings, root);
    let config = root.join("advisory.yml");
    let (status, report) = check(
        root,
        &["--config", config.to_str().unwrap(), "--write-baseline"],
    );
    assert_eq!(status, 0, "{report}");
    assert_eq!(counts(&report)["baselined"], 19);
    fs::copy(siblings.join("swap.lcov"), root.join("coverage.lcov")).unwrap();
    let cases = [("swap", root.to_path_buf(), config)];
    let reports = super::super::super::check_json_snapshot::assert_saved_fixture_report(
        "coverage_patch_sibling_declarations",
        &cases,
        &[],
        &[],
    );
    let swap = counts(&reports["swap"]["report"]);
    assert_eq!(
        (swap["new"].as_u64(), swap["stale"].as_u64()),
        (Some(19), Some(19))
    );
}
