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
