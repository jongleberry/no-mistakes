use super::*;
use serde_json::json;

#[test]
fn publish_and_check_path_handle_nested_dirs_updates_and_escapes() {
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().join("repo");
    let outside = workspace.path().join("outside");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();

    let nested = ".nested/dir/baseline.json";
    let nested_path = root.join(nested);
    assert!(!check_path(&root, &nested_path).unwrap());

    publish(&root, nested, &json!({"version": 1}), false).unwrap();
    assert!(check_path(&root, &nested_path).unwrap());

    publish(&root, nested, &json!({"version": 2}), true).unwrap();
    assert!(fs::read_to_string(&nested_path).unwrap().contains('2'));

    let dir_target = root.join("as-dir");
    fs::create_dir(&dir_target).unwrap();
    assert!(check_path(&root, &dir_target).is_err());
    assert!(publish(&root, "as-dir", &json!({}), true).is_err());
    assert!(publish(&root, "missing.json", &json!({}), true).is_err());
    assert!(publish(&root, nested, &json!({}), false).is_err());
    assert!(publish(&root.join("missing-root"), "b.json", &json!({}), false).is_err());
    assert!(check_path(&root.join("missing-root"), &nested_path).is_err());
    assert!(publish(
        &root,
        ".nested/dir/baseline.json/sub.json",
        &json!({}),
        false
    )
    .is_err());
    assert!(publish(
        &root,
        ".nested/dir/baseline.json/sub/out.json",
        &json!({}),
        false
    )
    .is_err());
    assert!(check_path(&root, &nested_path.join("sub.json")).is_err());
    assert!(check_path(&root, Path::new("")).is_err());
    assert!(staged_deletion(&root, nested).is_err());

    #[cfg(unix)]
    {
        let link_dir = root.join("escape-dir");
        std::os::unix::fs::symlink(&outside, &link_dir).unwrap();
        assert!(check_path(&root, &link_dir.join("baseline.json")).is_err());
        assert!(publish(&root, "escape-dir/baseline.json", &json!({}), false).is_err());
        assert!(publish(&root, "escape-dir/sub/baseline.json", &json!({}), false).is_err());
    }
}
