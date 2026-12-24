use super::tests_kafka::{source, welcome};
use crate::codebase::lang_frontends::kafka::{extract_kafka_topics_for, KafkaFile};
use std::path::Path;

fn topics(root: &str, rel: &str) -> (Vec<String>, Vec<String>) {
    extract_kafka_topics_for(&source(root, rel), KafkaFile::from_path(Path::new(rel)))
}

fn assert_static_pair(produce: &str, consume: &str) {
    let (produces, produce_consumes) = topics("kafka-languages", produce);
    let (consume_produces, consumes) = topics("kafka-languages", consume);
    assert_eq!(produces, welcome(), "{produce}");
    assert!(produce_consumes.is_empty(), "{produce}");
    assert!(consume_produces.is_empty(), "{consume}");
    assert_eq!(consumes, welcome(), "{consume}");
}

#[test]
fn csharp_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("csharp/produce.cs", "csharp/consume.cs");
}

#[test]
fn swift_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("swift/produce.swift", "swift/consume.swift");
}

#[test]
fn csharp_and_swift_kafka_shapes_and_negatives() {
    for (file, produced, consumed) in [
        (
            "csharp/shapes.cs",
            &[
                "cs.escaped\\name",
                "cs.named",
                "cs.partition",
                "cs.raw",
                "cs.reordered",
                "cs.sync",
            ][..],
            &[
                "cs.arr1",
                "cs.arr2",
                "cs.coll1",
                "cs.coll2",
                "cs.list",
                "cs.named_topics",
                "cs.typed_arr",
            ][..],
        ),
        ("csharp/unrelated.cs", &[], &[]),
        (
            "swift/shapes.swift",
            &["swift.escaped\\name", "swift.raw"],
            &[
                "swift.explicit_group",
                "swift.group1",
                "swift.group2",
                "swift.partition",
                "swift.single",
                "swift.unlabeled_arr",
                "swift.unlabeled_str",
            ],
        ),
        ("swift/unrelated.swift", &[], &[]),
    ] {
        let (producer_topics, consumer_topics) = topics("kafka-languages/regressions", file);
        assert_eq!(producer_topics, produced, "{file}");
        assert_eq!(consumer_topics, consumed, "{file}");
    }
}

#[test]
fn csharp_kafka_receiver_types_are_scoped_per_block_method_and_class() {
    let (produced, consumed) = topics("kafka-languages/regressions", "csharp/scoped_receivers.cs");
    assert_eq!(
        produced,
        vec![
            "cs.scope.conditional_once",
            "cs.scope.conditional_simple",
            "cs.scope.conditional_twice",
            "cs.scope.method_kafka_pub",
            "cs.scope.method_kafka_sync",
            "cs.scope.property_producer",
        ]
    );
    assert_eq!(
        consumed,
        vec![
            "cs.scope.bang_kafka",
            "cs.scope.block1_kafka",
            "cs.scope.call_expr_kafka",
            "cs.scope.declarator",
            "cs.scope.dynamic_receiver",
            "cs.scope.foreach_tuple_shadows_bus",
            "cs.scope.inherited_ident",
            "cs.scope.inherited_this",
            "cs.scope.kafka_param_over_bus_field",
            "cs.scope.lambda_untyped_multi",
            "cs.scope.lambda_untyped_single",
            "cs.scope.later_field_kafka",
            "cs.scope.method_kafka_sub",
            "cs.scope.nullable_object",
            "cs.scope.other_member_kafka",
            "cs.scope.outer_after_local",
            "cs.scope.paren_kafka",
            "cs.scope.primary_ctor_kafka",
            "cs.scope.switch_expr_kafka",
            "cs.scope.switch_stmt_kafka",
            "cs.scope.this_kafka_field",
            "cs.scope.try_kafka",
            "cs.scope.var_unknown_shadows_bus",
        ]
    );

    let (top_produced, top_consumed) =
        topics("kafka-languages/regressions", "csharp/scoped_top_level.cs");
    assert!(top_produced.is_empty());
    assert_eq!(top_consumed, vec!["cs.toplevel.kafka"]);
}
