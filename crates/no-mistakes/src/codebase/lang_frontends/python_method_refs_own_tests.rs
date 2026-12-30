// no-mistakes-disable-file test-correspondence: dispatch cases for python_method_refs.rs share the fixture helpers in python_method_refs_tests.rs
use super::tests::{fixture_root, python_facts, rows};
use super::{python_method_matches, python_method_target};

#[test]
fn python_own_method_with_unread_ancestry() {
    let root = fixture_root("python-own-method");
    let facts = python_facts(&root);
    for (method, annotated, local, constructed) in [
        ("Base.price", 5, 10, 8),
        ("OrderError.code", 6, 18, 9),
        ("Order.amount", 7, 26, 10),
    ] {
        let target = python_method_target(&facts, &root.join("models.py"), method).unwrap();
        let calls = python_method_matches(&facts, &target);
        assert_eq!(
            rows(&calls.certain, &root),
            vec![
                ("annotated.py".into(), annotated),
                ("models.py".into(), local)
            ],
            "{method}"
        );
        // An unknown __new__ could return a different object.
        assert_eq!(
            rows(&calls.uncertain, &root),
            vec![("constructed.py".into(), constructed)],
            "{method}"
        );
    }
}

#[test]
fn python_own_method_distinguishes_inherited_calls_and_hooks() {
    let root = fixture_root("python-own-method");
    let facts = python_facts(&root);
    for (file, method, certain, uncertain) in [
        (
            "mixed.py",
            "View.own",
            vec![("mixed.py", 14), ("use_mixed.py", 5)],
            vec![
                ("mixed.py", 24),
                ("use_mixed.py", 8),
                ("use_mixed.py", 15),
                ("use_mixed.py", 18),
            ],
        ),
        (
            "mixed.py",
            "Parent.inherited",
            vec![],
            vec![
                ("mixed.py", 15),
                ("mixed.py", 25),
                ("use_mixed.py", 6),
                ("use_mixed.py", 9),
                ("use_mixed.py", 16),
                ("use_mixed.py", 19),
            ],
        ),
        (
            "mixed.py",
            "Child.local",
            vec![("mixed.py", 23), ("use_mixed.py", 7)],
            vec![("use_mixed.py", 17)],
        ),
        (
            "hooks.py",
            "Guarded.guarded",
            vec![],
            vec![("hooks.py", 14), ("use_hooks.py", 5), ("use_hooks.py", 6)],
        ),
        (
            "hooks.py",
            "Product.value",
            vec![],
            vec![("use_hooks.py", 7)],
        ),
    ] {
        let target = python_method_target(&facts, &root.join(file), method).unwrap();
        let calls = python_method_matches(&facts, &target);
        let locations = |expected: Vec<(&str, u32)>| {
            expected
                .into_iter()
                .map(|(path, line)| (path.to_owned(), line))
                .collect::<Vec<_>>()
        };
        assert_eq!(rows(&calls.certain, &root), locations(certain), "{method}");
        assert_eq!(
            rows(&calls.uncertain, &root),
            locations(uncertain),
            "{method}"
        );
    }
}
