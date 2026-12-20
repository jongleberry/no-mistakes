use super::{check, fixture};
use std::{fs, path::PathBuf};

#[test]
fn guarded_offset_check_json_snapshot() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "guarded_offset_preview",
        &[("preview", fixture("guarded-offset"), PathBuf::new())],
        &[],
        &[],
    );
    let preview = &reports["preview"]["report"]["baselineRatchet"];
    assert_eq!(preview["stale"][0]["count"], 1);
    assert_eq!(preview["new"].as_array().unwrap().len(), 2);
    let baseline = ".no-mistakes-baseline.json";
    let initial = crate::saved_fixture::materialize_path(&fixture("guarded-offset-initial"));
    assert_eq!(check(initial.path(), &["--write-baseline"]).0, 0);
    let root = fixture("guarded-offset");
    assert_eq!(
        fs::read(initial.path().join(baseline)).unwrap(),
        fs::read(root.join(baseline)).unwrap()
    );
    let refused = crate::saved_fixture::materialize_path(&root);
    assert_eq!(check(refused.path(), &["--write-baseline"]).0, 1);
    let reviewed = crate::saved_fixture::materialize_path(&root);
    assert_eq!(
        check(reviewed.path(), &["--write-baseline", "--allow-growth"]).0,
        0
    );
    assert_eq!(check(reviewed.path(), &[]).0, 0);
    for case in ["guarded-offset-row", "guarded-offset-query"] {
        let changed = fixture(case);
        assert_eq!(
            fs::read(reviewed.path().join(baseline)).unwrap(),
            fs::read(changed.join(baseline)).unwrap()
        );
        let (status, report) = check(&changed, &[]);
        assert_eq!(status, 1);
        assert_eq!(
            report["baselineRatchet"]["new"].as_array().unwrap().len(),
            2
        );
    }
}
