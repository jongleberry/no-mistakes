use super::{Attachment, Module, Modules, Path, PathSet};

#[test]
fn repeated_root_queries_share_successful_and_cyclic_walks() {
    let root = Path::new("lib.rs");
    let child = Path::new("child.rs");
    let cycle = Path::new("cycle.rs");
    let roots = PathSet::from_iter([root.to_owned()]);
    let files = PathSet::from_iter([child.to_owned(), cycle.to_owned()]);
    let mut modules = Modules::new(&[], &files, &roots, &files, false);
    for (file, parent) in [(child, root), (cycle, cycle)] {
        modules.parents.insert(
            file.to_owned(),
            vec![Attachment {
                module: Module::root(parent),
                test_only: false,
                include_only: false,
                expr_include: false,
            }],
        );
    }
    modules.crate_roots.clear();
    modules.index_crate_roots();
    for _ in 0..2 {
        assert_eq!(modules.crate_root(child).unwrap().file, root);
        assert!(modules.crate_root(cycle).is_none());
        assert_eq!(modules.crate_roots.len(), 2);
    }
}
