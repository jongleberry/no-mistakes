// no-mistakes-disable-file test-correspondence: child module of python_method_refs_tests.rs
use super::tests::{fixture_root, python_facts, rows};
use super::{python_method_matches, python_method_target};

#[test]
fn python_receiver_edge_owner_changes_are_proven_or_uncertain() {
    let root = fixture_root("python-method-receivers-edge");
    let facts = python_facts(&root);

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

    for (class, line) in [("DecoratedCart", 16), ("MethodDecorated", 30)] {
        let decorated = root.join("decorated.py");
        let target = python_method_target(&facts, &decorated, &format!("{class}.decorated_total"))
            .expect("decorated total");
        let matches = python_method_matches(&facts, &target);
        assert!(
            rows(&matches.uncertain, &root).contains(&("decorated.py".into(), line)),
            "{class} matches: {matches:?}"
        );
    }

    let nested_rebind = root.join("nested_rebind.py");
    let target = python_method_target(&facts, &nested_rebind, "Outer.Cart.nested_total")
        .expect("rebound nested total");
    let matches = python_method_matches(&facts, &target);
    assert!(rows(&matches.uncertain, &root).contains(&("nested_rebind.py".into(), 15)));
    assert!(matches.certain.is_empty());

    let local_nested = root.join("local_nested.py");
    let target = python_method_target(
        &facts,
        &local_nested,
        "outer_factory.<locals>.Outer.Cart.local_total",
    )
    .expect("local nested total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![("local_nested.py".into(), 7)]
    );

    let duplicate = root.join("duplicate_choice.py");
    let target = python_method_target(&facts, &duplicate, "Choice.choice_total")
        .expect("duplicate choice total");
    let matches = python_method_matches(&facts, &target);
    assert!(rows(&matches.uncertain, &root).contains(&("duplicate_choice.py".into(), 15)));
    assert!(matches.certain.is_empty());

    let unicode = root.join("unicode_types.py");
    let target =
        python_method_target(&facts, &unicode, "Café.unicode_total").expect("unicode total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![("unicode_types.py".into(), 7)]
    );

    let subscript = root.join("computed_subscript.py");
    let target =
        python_method_target(&facts, &subscript, "Cart.subscript_total").expect("subscript total");
    let matches = python_method_matches(&facts, &target);
    for line in [32, 36] {
        assert!(
            rows(&matches.uncertain, &root).contains(&("computed_subscript.py".into(), line)),
            "computed subscript line {line}: {matches:?}"
        );
    }

    let generic = root.join("generic_subscript.py");
    for (class, method, line) in [
        ("Pep695Cart", "generic_total", 25),
        ("TypingCart", "typing_generic_total", 29),
    ] {
        let target = python_method_target(&facts, &generic, &format!("{class}.{method}"))
            .expect("generic subscript total");
        let matches = python_method_matches(&facts, &target);
        assert_eq!(
            rows(&matches.certain, &root),
            vec![("generic_subscript.py".into(), line)],
            "{class} matches: {matches:?}"
        );
    }

    let new_override = root.join("new_override.py");
    let target = python_method_target(&facts, &new_override, "NewCart.new_total")
        .expect("new override total");
    let matches = python_method_matches(&facts, &target);
    for line in [15, 23] {
        assert!(
            rows(&matches.uncertain, &root).contains(&("new_override.py".into(), line)),
            "new override line {line}: {matches:?}"
        );
    }
    assert!(matches.certain.is_empty());

    let walrus_default = root.join("class_scope_walrus.py");
    let target = python_method_target(&facts, &walrus_default, "WalrusDefault.default_total")
        .expect("walrus default total");
    let matches = python_method_matches(&facts, &target);
    assert!(rows(&matches.uncertain, &root).contains(&("class_scope_walrus.py".into(), 9)));

    let self_write = root.join("self_member_write.py");
    let target = python_method_target(&facts, &self_write, "SelfWrite.selfwrite_total")
        .expect("self write total");
    let matches = python_method_matches(&facts, &target);
    assert!(rows(&matches.uncertain, &root).contains(&("self_member_write.py".into(), 10)));
}
