use super::HeadTree;
use git2::{FileMode, Repository, Signature};

fn init_commit_with_objects() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    let regular = repo.blob(b"export const ok = 1;\n").unwrap();
    let invalid_utf8 = repo.blob(&[0xff, 0xfe]).unwrap();
    let link_target = repo.blob(b"ok.mts").unwrap();

    let mut sub = repo.treebuilder(None).unwrap();
    sub.insert("nested.mts", regular, i32::from(FileMode::Blob))
        .unwrap();
    let sub_id = sub.write().unwrap();

    let mut root = repo.treebuilder(None).unwrap();
    root.insert("ok.mts", regular, i32::from(FileMode::Blob))
        .unwrap();
    root.insert("bad.mts", invalid_utf8, i32::from(FileMode::Blob))
        .unwrap();
    root.insert("link.mts", link_target, i32::from(FileMode::Link))
        .unwrap();
    root.insert("sub", sub_id, i32::from(FileMode::Tree))
        .unwrap();
    let tree = repo.find_tree(root.write().unwrap()).unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    repo.commit(Some("HEAD"), &author, &author, "seed", &tree, &[])
        .unwrap();
    dir
}

#[test]
fn reads_regular_files_from_root_and_subdir() {
    let dir = init_commit_with_objects();
    let root_tree = HeadTree::open(dir.path(), "HEAD").unwrap();
    assert_eq!(
        root_tree.read_utf8("ok.mts").unwrap().as_ref(),
        "export const ok = 1;\n"
    );
    let sub_dir = dir.path().join("sub");
    std::fs::create_dir(&sub_dir).unwrap();
    let sub_tree = HeadTree::open(&sub_dir, "HEAD").unwrap();
    assert_eq!(
        sub_tree.read_utf8("nested.mts").unwrap().as_ref(),
        "export const ok = 1;\n"
    );
    let err = sub_tree.read_utf8("missing.mts").unwrap_err().to_string();
    assert!(err.contains("sub/missing.mts"), "{err}");
    let link_err = root_tree.read_utf8("link.mts").unwrap_err().to_string();
    assert!(link_err.contains("not a regular file"), "{link_err}");
    let utf8_err = root_tree.read_utf8("bad.mts").unwrap_err().to_string();
    assert!(utf8_err.contains("invalid UTF-8"), "{utf8_err}");
}
