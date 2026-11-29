use super::super::{load::prepare_file, tests::fixture_root};
use std::path::Path;

#[test]
fn multiple_declarations_reuse_the_view_reference_sources() {
    let root = fixture_root();
    let view = prepare_file(Path::new("python/greeter.py"), Some(&root), None)
        .expect("prepare facts")
        .expect("python view");
    assert!(view.linked_sources.get().is_none());

    let live = view.reference_files("Greeter");
    assert_eq!(live.len(), 1);
    assert!(live.contains(&view.root.join("python/caller.py")));
    let linked = view.linked_sources.get().expect("cached sources");

    assert!(view.reference_files("Unused").is_empty());
    assert!(std::ptr::eq(
        linked,
        view.linked_sources.get().expect("reused sources")
    ));
}
