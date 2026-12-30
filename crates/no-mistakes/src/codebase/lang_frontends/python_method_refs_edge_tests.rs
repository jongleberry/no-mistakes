// no-mistakes-disable-file test-correspondence: child module of python_method_refs_tests.rs
use super::tests::{fixture_root, python_facts, rows};
use super::{python_method_matches, python_method_target};

#[test]
fn python_receiver_edge_module_and_scope_rows_are_proven_or_uncertain() {
    let root = fixture_root("python-method-receivers-edge");
    let facts = python_facts(&root);
    let cart = root.join("cart.py");

    let target = python_method_target(&facts, &cart, "Cart.total").expect("edge Cart.total");
    let matches = python_method_matches(&facts, &target);
    assert_eq!(
        rows(&matches.certain, &root),
        vec![
            ("comprehension_outer.py".into(), 6),
            ("module_alias_use.py".into(), 5),
            ("module_collision.py".into(), 10),
            ("reexport_alias.py".into(), 6),
            ("scope_declarations.py".into(), 8),
            ("scope_declarations.py".into(), 16),
            ("scope_semantics.py".into(), 27),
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
            ("member_write_alias.py".into(), 8),
            ("member_writes.py".into(), 7),
            ("object_annotation.py".into(), 2),
            ("reexport_alias.py".into(), 10),
            ("reexport_shadow.py".into(), 5),
            ("scope_semantics.py".into(), 12),
            ("scope_semantics.py".into(), 16),
            ("scope_semantics.py".into(), 20),
            ("scope_semantics.py".into(), 24),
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
}
