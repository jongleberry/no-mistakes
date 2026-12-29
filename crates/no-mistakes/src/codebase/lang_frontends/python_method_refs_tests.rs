use super::{
    c3_linearization, python_method_matches, python_method_target, PythonClassId, PythonMethodUse,
};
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

    let diamond = PythonClassId {
        file: root.join("bases.py"),
        name: "CartDiamond".into(),
    };
    let mut cache = super::C3Cache::default();
    assert!(c3_linearization(&facts, &diamond, &mut Vec::new(), &mut cache).is_some());
    for name in ["CartDiamond", "CartLeft", "CartRight", "Cart"] {
        assert!(
            cache.contains_key(&PythonClassId {
                file: root.join(if name == "Cart" {
                    "cart.py"
                } else {
                    "bases.py"
                }),
                name: name.into(),
            }),
            "missing cached linearization for {name}"
        );
    }

    let target = python_method_target(&facts, &cart, "Cart.total").expect("Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![
            ("alias.py".into(), 5),
            ("alias.py".into(), 10),
            ("alias.py".into(), 14),
            ("bases.py".into(), 9),
            ("bindings.py".into(), 84),
            ("bindings.py".into(), 91),
            ("cart.py".into(), 6),
            ("definitions.py".into(), 12),
            ("definitions.py".into(), 16),
            ("definitions.py".into(), 21),
            ("definitions.py".into(), 26),
            ("definitions.py".into(), 38),
            ("definitions.py".into(), 42),
            ("definitions.py".into(), 46),
            ("prime.py".into(), 6),
            ("reexported.py".into(), 6),
            ("reexported.py".into(), 10),
            ("shadow.py".into(), 13),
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
        vec![
            ("bases.py".into(), 21),
            ("bases.py".into(), 26),
            ("bases.py".into(), 39),
            ("bases.py".into(), 65),
            ("bindings.py".into(), 9),
            ("bindings.py".into(), 16),
            ("bindings.py".into(), 22),
            ("bindings.py".into(), 28),
            ("bindings.py".into(), 35),
            ("bindings.py".into(), 44),
            ("bindings.py".into(), 52),
            ("bindings.py".into(), 59),
            ("bindings.py".into(), 65),
            ("bindings.py".into(), 71),
            ("bindings.py".into(), 77),
            ("bindings.py".into(), 83),
            ("bindings.py".into(), 90),
            ("bindings.py".into(), 99),
            ("bindings.py".into(), 112),
            ("external_use.py".into(), 6),
            ("loose.py".into(), 2),
            ("nonlocal_rebind.py".into(), 12),
            ("returned.py".into(), 10),
        ]
    );

    let target = python_method_target(&facts, &cart, "total").expect("total");
    let matches = python_method_matches(&facts, &target);
    let certain = rows(&matches.certain, &root);
    assert!(certain.contains(&("shop.py".into(), 6)), "{certain:?}");
    assert!(certain.contains(&("shop.py".into(), 25)), "{certain:?}");

    assert!(python_method_target(&facts, &cart, "Cart.missing").is_none());
    assert!(python_method_target(&facts, &cart, "Missing.total").is_none());
    assert!(python_method_target(&facts, &cart, "Outer.Cart.total").is_none());

    let nested = root.join("nested.py");
    let target = python_method_target(&facts, &nested, "Cart.total").expect("nested Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![("nested.py".into(), 16)]
    );
    assert!(!rows(&matches.uncertain, &root)
        .iter()
        .any(|(file, _)| file == "nested.py"));

    let target =
        python_method_target(&facts, &nested, "Outer.Cart.total").expect("nested Outer.Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![
            ("nested.py".into(), 12),
            ("nested.py".into(), 20),
            ("nested_use.py".into(), 5),
        ]
    );
    assert!(!rows(&matches.uncertain, &root)
        .iter()
        .any(|(file, _)| file == "nested.py"));

    let bases = root.join("bases.py");
    let target = python_method_target(&facts, &bases, "CartRight.total").expect("CartRight.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(rows(&matches.certain, &root), vec![("bases.py".into(), 55)]);
    assert!(!rows(&matches.uncertain, &root)
        .iter()
        .any(|(file, line)| file == "bases.py" && *line == 55));

    let target = python_method_target(&facts, &cart, "Cart.unused").expect("Cart.unused");
    let matches = python_method_matches(&facts, &target);
    assert!(matches.certain.is_empty());
    assert!(matches.uncertain.is_empty());
}

#[test]
fn python_receiver_edge_cases_are_proven_or_uncertain() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/symbols/python-method-receivers-edge"),
    );
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| root.join(path))
        .collect();
    let store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    let facts = collect_python_facts(&root, &files, &[".".into()], &store);
    let cart = root.join("cart.py");

    let target = python_method_target(&facts, &cart, "Cart.total").expect("edge Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![
            ("comprehension_outer.py".into(), 6),
            ("module_collision.py".into(), 10),
            ("reexport_alias.py".into(), 6),
            ("scoped_annassign.py".into(), 10),
            ("scoped_annotation.py".into(), 10),
            ("scoped_base.py".into(), 12),
        ]
    );
    assert_eq!(
        rows(&matches.uncertain, &root),
        vec![
            ("class_overwrite.py".into(), 9),
            ("class_overwrite.py".into(), 20),
            ("class_overwrite.py".into(), 30),
            ("class_overwrite.py".into(), 41),
            ("class_overwrite.py".into(), 52),
            ("class_overwrite.py".into(), 65),
            ("class_overwrite.py".into(), 77),
            ("conflicting_aliases.py".into(), 6),
            ("object_annotation.py".into(), 2),
            ("reexport_alias.py".into(), 10),
            ("reexport_shadow.py".into(), 5),
            ("self_rebind.py".into(), 7),
            ("self_rebind.py".into(), 19),
            ("self_rebind.py".into(), 25),
            ("wildcard_use.py".into(), 10),
        ]
    );

    let relative = root.join("reltest/cart.py");
    let target =
        python_method_target(&facts, &relative, "Cart.total").expect("relative Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![
            ("reltest/use.py".into(), 5),
            ("reltest/use_pkg.py".into(), 5)
        ]
    );

    let object = root.join("object_base.py");
    let target = python_method_target(&facts, &object, "Cart.total").expect("object Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![("object_base.py".into(), 11)]
    );
    assert!(!rows(&matches.uncertain, &root)
        .iter()
        .any(|(file, line)| file == "object_base.py" && *line == 11));

    let self_rebind = root.join("self_rebind.py");
    let target =
        python_method_target(&facts, &self_rebind, "SelfRebind.total").expect("SelfRebind.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![("self_rebind.py".into(), 10)]
    );
    assert_eq!(
        rows(&matches.uncertain, &root)
            .into_iter()
            .filter(|(file, _)| file == "self_rebind.py")
            .collect::<Vec<_>>(),
        vec![
            ("self_rebind.py".into(), 7),
            ("self_rebind.py".into(), 19),
            ("self_rebind.py".into(), 25),
        ]
    );

    let overwritten = root.join("class_overwrite.py");
    for (class, line) in [
        ("NestedOverwrite", 9),
        ("WalrusOverwrite", 20),
        ("ImportOverwrite", 30),
        ("LoopOverwrite", 41),
        ("WithOverwrite", 52),
        ("ExceptOverwrite", 65),
        ("MatchOverwrite", 77),
    ] {
        let target = python_method_target(&facts, &overwritten, &format!("{class}.total"))
            .expect("overwritten total");
        let matches = python_method_matches(&facts, &target);
        assert!(
            rows(&matches.uncertain, &root).contains(&("class_overwrite.py".into(), line)),
            "{class} matches: {matches:?}"
        );
    }
}
