use std::path::Path;
use std::sync::Arc;

#[test]
fn apply_filesystem_config_fast_path_tracks_outside_fixtures_accurately() {
    let root = Path::new("/srv/demo");
    let fixtures_bit = super::admittable_dir_bit("fixtures");
    let dist_bit = super::admittable_dir_bit("dist");

    let nested_only = Arc::new(vec![root.join("dist/fixtures/item.ts")]);
    let mut files = super::GraphFiles::from_files(vec![root.join("src/app.ts")]);
    files.set_deferred_skipped_candidates(root, nested_only, Vec::new(), true);
    assert_eq!(files.candidate_dir_mask(), dist_bit | fixtures_bit);
    files.apply_filesystem_config(&[], false);
    assert_eq!(files.candidate_dir_mask(), 0);
    assert_eq!(files.withheld_build_output_mask(), dist_bit);

    let mixed = Arc::new(vec![
        root.join("dist/a.ts"),
        root.join("src/fixtures/item.ts"),
    ]);
    let mut files = super::GraphFiles::from_files(vec![root.join("src/app.ts")]);
    files.set_deferred_skipped_candidates(root, mixed, Vec::new(), true);
    assert_eq!(files.candidate_dir_mask(), dist_bit | fixtures_bit);
    files.apply_filesystem_config(&[], false);
    assert_eq!(files.candidate_dir_mask(), fixtures_bit);
    assert_eq!(files.withheld_build_output_mask(), dist_bit);
}
