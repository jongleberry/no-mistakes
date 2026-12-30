// no-mistakes-disable-file test-correspondence: dispatch cases for python_method_refs.rs share the fixture helpers in python_method_refs_tests.rs
use super::tests::{fixture_root, python_facts, rows};
use super::{python_method_matches, python_method_target};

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
    // Even a direct method can be intercepted by an unread parent of Stable.
    assert!(matches.certain.is_empty());
    assert_eq!(
        rows(&matches.uncertain, &root),
        vec![("bases.py".into(), 61)]
    );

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

#[test]
fn unread_later_base_can_intercept_direct_and_inherited_methods() {
    let root = fixture_root("python-later-base");
    let facts = python_facts(&root);
    let view = root.join("view.py");
    for (method, expected) in [
        (
            "Base.price",
            vec![("client.py".into(), 5), ("view.py".into(), 8)],
        ),
        ("Parent.fee", vec![("client.py".into(), 8)]),
    ] {
        let target = python_method_target(&facts, &view, method).unwrap();
        let calls = python_method_matches(&facts, &target);
        assert!(calls.certain.is_empty(), "{method}: {calls:?}");
        assert_eq!(rows(&calls.uncertain, &root), expected, "{method}");
    }
    let target = python_method_target(&facts, &view, "Readable.amount").unwrap();
    let calls = python_method_matches(&facts, &target);
    assert_eq!(rows(&calls.certain, &root), vec![("client.py".into(), 11)]);
    assert!(calls.uncertain.is_empty());
}

#[test]
fn readable_inherited_hook_intercepts_even_direct_methods() {
    let root = fixture_root("python-later-base");
    let facts = python_facts(&root);
    for method in ["Item.cost", "Direct.cost"] {
        let target = python_method_target(&facts, &root.join("hooks.py"), method).unwrap();
        let calls = python_method_matches(&facts, &target);
        assert!(calls.certain.is_empty(), "{method}: {calls:?}");
        assert_eq!(
            rows(&calls.uncertain, &root),
            vec![("client.py".into(), 14), ("hooks.py".into(), 20)]
        );
    }
}
