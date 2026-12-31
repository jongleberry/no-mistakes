use crate::codebase::lang_frontends::kafka::{extract_kafka_topics_for, KafkaFile};
use std::path::{Path, PathBuf};

fn saved_go_kafka_client(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/lang-frontends/go-kafka-clients/fixture")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

#[test]
fn go_kafka_extended_clients_and_negative_controls() {
    let (sent, prod_reads) = extract_kafka_topics_for(
        &saved_go_kafka_client("producer.go"),
        KafkaFile::from_path(Path::new("producer.go")),
    );
    assert_eq!(
        sent,
        [
            "orders.archived",
            "orders.created",
            "orders.direct",
            "orders.grouped",
            "orders.updated",
        ]
    );
    assert!(prod_reads.is_empty());
    let (cons_writes, received) = extract_kafka_topics_for(
        &saved_go_kafka_client("consumer.go"),
        KafkaFile::from_path(Path::new("consumer.go")),
    );
    assert!(cons_writes.is_empty());
    assert_eq!(
        received,
        [
            "orders.archived",
            "orders.created",
            "orders.direct",
            "orders.grouped",
            "orders.updated",
        ]
    );
    let (aliased_sent, aliased_received) = extract_kafka_topics_for(
        &saved_go_kafka_client("aliased.go"),
        KafkaFile::from_path(Path::new("aliased.go")),
    );
    assert_eq!(aliased_sent, ["orders.aliased", "orders.franz"]);
    assert_eq!(aliased_received, ["orders.aliased", "orders.franz"]);
    let (nats_sent, nats_received) = extract_kafka_topics_for(
        &saved_go_kafka_client("nats.go"),
        KafkaFile::from_path(Path::new("nats.go")),
    );
    assert!(nats_sent.is_empty());
    assert!(nats_received.is_empty());
}
