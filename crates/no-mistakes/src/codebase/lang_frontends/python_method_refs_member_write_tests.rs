// no-mistakes-disable-file test-correspondence: child module of python_method_refs_tests.rs
use super::tests::{fixture_root, python_facts};

#[test]
fn python_receiver_member_statement_writes_invalidate_method_names() {
    let root = fixture_root("python-method-receivers-edge");
    let facts = python_facts(&root);
    let class = facts
        .python_methods
        .classes
        .values()
        .find(|class| class.name == "MemberStatementWrites")
        .expect("MemberStatementWrites class");

    assert_eq!(
        class
            .rebound_members
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec![
            "aliased_import",
            "annotated",
            "as_capture",
            "assigned",
            "augmented",
            "class_capture",
            "deleted",
            "for_target",
            "from_import",
            "list_second",
            "mapping_capture",
            "rest_capture",
            "sequence_capture",
            "star_capture",
            "starred",
            "tuple_first",
        ]
    );
    for name in [
        "PatternInput",
        "for_else",
        "if_else",
        "loop_else",
        "try_else",
        "try_finally",
        "while_method",
    ] {
        assert!(
            class.unknown_methods.contains(name),
            "{name} missing from {:?}",
            class.unknown_methods
        );
    }
    for name in ["assigned", "sequence_capture", "class_capture"] {
        assert!(
            class.unknown_methods.contains(name),
            "{name} missing from {:?}",
            class.unknown_methods
        );
    }

    for name in ["InvalidGetitemLongBody", "InvalidGetitemNoParameter"] {
        let class = facts
            .python_methods
            .classes
            .values()
            .find(|class| class.name == name)
            .expect("invalid __class_getitem__ class");
        assert!(class.unknown_methods.contains("__class_getitem__"));
        assert!(!class.identity_subscript);
    }
}
