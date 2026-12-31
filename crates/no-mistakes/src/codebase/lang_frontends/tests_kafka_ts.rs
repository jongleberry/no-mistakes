use super::tests_kafka::source;
use crate::codebase::lang_frontends::kafka::{extract_kafka_topics_for, KafkaFile};
use std::path::Path;

fn topics(rel: &str) -> (Vec<String>, Vec<String>) {
    extract_kafka_topics_for(
        &source("kafka-languages/regressions", rel),
        KafkaFile::from_path(Path::new(rel)),
    )
}

#[test]
fn typescript_kafka_tracks_bound_kafka_receivers_and_skips_http_or_shadowed_sends() {
    let (produces, consumes) = topics("typescript/nest-receivers.ts");
    assert_eq!(
        produces,
        vec![
            "order.alias",
            "order.assigned",
            "order.cast",
            "order.ctor",
            "order.factory",
            "order.inject",
            "order.kafkajs",
            "order.local_new",
            "order.non_null",
            "order.ns_field",
            "order.optional",
            "order.param",
            "order.private_field",
            "order.subclass",
        ]
    );
    assert_eq!(consumes, vec!["order.sub_arr", "order.sub_obj"]);

    let (neg_produces, neg_consumes) = topics("typescript/non-kafka-send.ts");
    assert!(neg_produces.is_empty(), "{neg_produces:?}");
    assert!(neg_consumes.is_empty(), "{neg_consumes:?}");

    let (cjs_produces, cjs_consumes) = topics("typescript/commonjs-kafka.js");
    assert_eq!(cjs_produces, vec!["order.cjs"]);
    assert!(cjs_consumes.is_empty(), "{cjs_consumes:?}");
}
