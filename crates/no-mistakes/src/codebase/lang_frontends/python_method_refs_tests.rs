use super::{
    c3_linearization, python_method_matches, python_method_target, PythonClassId, PythonMethodUse,
};
use crate::codebase::lang_frontends::collect_python_facts;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    fixture_root("python-method-receivers")
}

pub(super) fn fixture_root(fixture: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../fixtures/symbols/{fixture}")),
    )
}

pub(super) fn python_facts(root: &Path) -> crate::codebase::lang_frontends::LangFactMap {
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(root)
        .into_iter()
        .map(|path| root.join(path))
        .collect();
    let store = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    collect_python_facts(root, &files, &[".".into()], &store)
}

pub(super) fn rows(uses: &[PythonMethodUse], root: &Path) -> Vec<(String, u32)> {
    uses.iter()
        .map(|use_| {
            (
                use_.file
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
                use_.line,
            )
        })
        .collect()
}

#[test]
fn python_receiver_method_matches_are_certain_only_when_owner_proven() {
    let root = root();
    let facts = python_facts(&root);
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
            ("bases.py".into(), 9),
            ("bindings.py".into(), 84),
            ("bindings.py".into(), 91),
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
            ("shop.py".into(), 20),
            ("shop.py".into(), 34),
            ("shop.py".into(), 40),
        ]
    );
    assert_eq!(
        rows(&matches.uncertain, &root),
        vec![
            ("alias.py".into(), 14),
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
            ("cart.py".into(), 6),
            ("external_use.py".into(), 6),
            ("loose.py".into(), 2),
            ("nonlocal_rebind.py".into(), 12),
            ("returned.py".into(), 10),
            ("shop.py".into(), 15),
            ("shop.py".into(), 29),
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
fn python_receiver_dispatch_distinguishes_construction_from_declared_types() {
    let root = fixture_root("python-dispatch");
    let facts = python_facts(&root);
    for (file, method, lines) in [
        ("base.py", "Base.price", vec![8]),
        ("child.py", "Child.price", vec![7, 10]),
    ] {
        let target = python_method_target(&facts, &root.join(file), method).unwrap();
        let matches = python_method_matches(&facts, &target);
        let expected: Vec<_> = lines
            .into_iter()
            .map(|line| ("use.py".to_owned(), line))
            .collect();
        assert_eq!(rows(&matches.certain, &root), expected, "{method}");
        assert_eq!(
            rows(&matches.uncertain, &root),
            vec![
                ("base.py".into(), 6),
                ("base.py".into(), 14),
                ("child.py".into(), 10),
                ("child.py".into(), 14),
                ("child.py".into(), 15),
                ("child.py".into(), 16),
                ("use.py".into(), 23),
                ("use.py".into(), 36),
            ],
            "{method}"
        );
    }
}

#[test]
fn python_incomplete_dispatch_keeps_known_ancestors_and_exact_receivers_separate() {
    let root = fixture_root("python-incomplete-dispatch");
    let facts = python_facts(&root);
    let bases = root.join("bases.py");
    let children = root.join("children.py");
    for (file, method) in [
        (&children, "Discount.price"),
        (&children, "Refund.price"),
        (&children, "Special.price"),
        (&bases, "Catalog.price"),
        (&bases, "ChargeError.price"),
        (&bases, "Product.price"),
        (&bases, "Plain.price"),
    ] {
        let target = python_method_target(&facts, file, method).unwrap();
        let matches = python_method_matches(&facts, &target);
        assert_eq!(
            rows(&matches.uncertain, &root),
            vec![
                ("bases.py".into(), 9),
                ("bases.py".into(), 14),
                ("bases.py".into(), 22),
                ("bases.py".into(), 27),
                ("bases.py".into(), 35),
                ("bases.py".into(), 40),
                ("calls.py".into(), 5),
                ("calls.py".into(), 6),
                ("calls.py".into(), 7),
            ],
            "{method}"
        );
        let certain = match method {
            "Plain.price" => vec![
                ("bases.py".into(), 48),
                ("bases.py".into(), 53),
                ("calls.py".into(), 8),
            ],
            "Product.price" => vec![("calls.py".into(), 9)],
            _ => vec![],
        };
        assert_eq!(rows(&matches.certain, &root), certain, "{method}");
    }

    let stable = python_method_target(&facts, &bases, "Stable.code").unwrap();
    let matches = python_method_matches(&facts, &stable);
    assert_eq!(rows(&matches.certain, &root), vec![("bases.py".into(), 61)]);
    assert!(matches.uncertain.is_empty());

    // An unread sibling base may supply the method without a local override.
    let target = python_method_target(&facts, &children, "Local.label").unwrap();
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.uncertain, &root),
        vec![("children.py".into(), 25)]
    );
    assert_eq!(rows(&matches.certain, &root), vec![("calls.py".into(), 15)]);
}

#[test]
fn python_incomplete_dispatch_distinguishes_dynamic_missing_and_conditional_methods() {
    let root = fixture_root("python-incomplete-dispatch");
    let facts = python_facts(&root);
    let file = root.join("dynamic.py");
    let target = python_method_target(&facts, &file, "Target.send").unwrap();
    let matches = python_method_matches(&facts, &target);
    assert_eq!(rows(&matches.certain, &root), vec![("use.py".into(), 8)]);
    assert_eq!(
        rows(&matches.uncertain, &root),
        vec![
            ("use.py".into(), 4),
            ("use.py".into(), 5),
            ("use.py".into(), 6)
        ]
    );
    for (symbol, line) in [
        ("Conditional.check", 9),
        ("check", 9),
        ("Conditional.validate", 10),
    ] {
        let target = python_method_target(&facts, &file, symbol).unwrap();
        let matches = python_method_matches(&facts, &target);
        assert!(matches.certain.is_empty());
        assert_eq!(
            rows(&matches.uncertain, &root),
            vec![("use.py".into(), line)]
        );
    }
}
