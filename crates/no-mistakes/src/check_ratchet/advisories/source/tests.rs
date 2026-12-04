use super::*;

#[test]
fn source_lookup_keeps_a_literal_backslash_in_the_native_name() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/queue-suppression");
    let workspace = crate::test_support::materialize_saved_fixture(&fixture);
    let root = workspace.path();
    let path = root.join(r"dir\usage.ts");
    std::fs::rename(root.join("usage.ts"), &path).unwrap();
    let sources = crate::codebase::rules::source_store_for_files(&[path]);
    let mut files = BTreeMap::new();

    assert_eq!(
        line_at(&mut files, &sources, root, r"dir\usage.ts", 1).0,
        "// no-mistakes-disable-next-line queues-check"
    );
    assert_eq!(
        line_at(&mut files, &sources, root, "dir/usage.ts", 1),
        ("", None)
    );
}
