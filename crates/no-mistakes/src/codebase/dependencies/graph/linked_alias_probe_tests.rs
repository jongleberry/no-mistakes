use super::LinkedInputs;
use std::path::PathBuf;

#[test]
fn pytest_plugins_defer_link_expansion_until_a_file_needs_it() {
    use crate::codebase::test_discovery::python_layout::PythonLayout;
    use crate::codebase::ts_source::VisiblePathSnapshot;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(
            "../../test-cases/tests-plan-from-git-diff/linked-target/native-inputs/testpaths-child",
        )
        .canonicalize()
        .unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let link = root.join("alias");
    let target = root.join("real");
    sources
        .plan_links
        .set(
            LinkedInputs {
                root: root.clone(),
                links: [(link.clone(), target.clone())].into_iter().collect(),
                directory_links: [link.clone()].into_iter().collect(),
                skip: Vec::new(),
            }
            .into(),
        )
        .unwrap();
    let layout = PythonLayout::new(&root, &sources);
    let before = super::probe::DIRECTORY_SORTS.get();
    assert!(layout.configured_plugins().is_empty());
    assert_eq!(super::probe::DIRECTORY_SORTS.get(), before);
    for _ in 0..2 {
        let mut crossed = Vec::new();
        layout.add_testpath_links(&target.join("test_item.py"), &mut crossed);
        assert_eq!(crossed, std::slice::from_ref(&link));
    }
    assert_eq!(super::probe::DIRECTORY_SORTS.get(), before + 1);
}
