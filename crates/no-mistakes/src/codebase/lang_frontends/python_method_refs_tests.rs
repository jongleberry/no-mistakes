use super::{python_method_matches, python_method_target, PythonMethodUse};
use crate::codebase::lang_frontends::collect_python_facts;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/symbols/python-method-receivers"),
    )
}

fn rows(uses: &[PythonMethodUse], root: &Path) -> Vec<(String, u32)> {
    uses.iter()
        .map(|use_| {
            (
                use_.file
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                use_.line,
            )
        })
        .collect()
}

#[test]
fn python_receiver_method_matches_are_certain_only_when_owner_proven() {
    let root = root();
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| root.join(path))
        .collect();
    let store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    let facts = collect_python_facts(&root, &files, &[".".into()], &store);
    let cart = root.join("cart.py");

    let target = python_method_target(&facts, &cart, "Cart.total").expect("Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![
            ("alias.py".into(), 5),
            ("alias.py".into(), 10),
            ("alias.py".into(), 14),
            ("cart.py".into(), 6),
            ("prime.py".into(), 6),
            ("reexported.py".into(), 6),
            ("reexported.py".into(), 10),
            ("shop.py".into(), 6),
            ("shop.py".into(), 11),
            ("shop.py".into(), 15),
            ("shop.py".into(), 20),
            ("shop.py".into(), 29),
            ("shop.py".into(), 34),
            ("shop.py".into(), 40),
        ]
    );
    assert_eq!(
        rows(&matches.uncertain, &root),
        vec![("loose.py".into(), 2), ("returned.py".into(), 10)]
    );

    let target = python_method_target(&facts, &cart, "total").expect("total");
    let matches = python_method_matches(&facts, &target);
    let certain = rows(&matches.certain, &root);
    assert!(certain.contains(&("shop.py".into(), 6)), "{certain:?}");
    assert!(certain.contains(&("shop.py".into(), 25)), "{certain:?}");

    assert!(python_method_target(&facts, &cart, "Cart.missing").is_none());
    assert!(python_method_target(&facts, &cart, "Missing.total").is_none());
    assert!(python_method_target(&facts, &cart, "Outer.Cart.total").is_none());

    let target = python_method_target(&facts, &cart, "Cart.unused").expect("Cart.unused");
    let matches = python_method_matches(&facts, &target);
    assert!(matches.certain.is_empty());
    assert!(matches.uncertain.is_empty());
}
