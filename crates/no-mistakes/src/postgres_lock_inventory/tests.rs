use super::*;

#[test]
fn publish_and_staged_deletion_enforce_parent_and_file_invariants() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let baseline = LockInventoryBaseline::default().into_json_lines().unwrap();
    super::write::publish_bytes(root, "nested/sub/baseline.json", &baseline, false).unwrap();
    assert!(
        super::write::publish_bytes(root, "nested/sub/baseline.json", &baseline, false).is_err()
    );
    super::write::publish_bytes(root, "nested/sub/baseline.json", &baseline, true).unwrap();
    assert!(super::write::publish_bytes(root, "nested/sub", &baseline, true).is_err());
    assert!(super::write::publish_bytes(root, "missing.json", &baseline, true).is_err());
    assert!(super::write::staged_deletion(root, "baseline.json").is_err());
}
