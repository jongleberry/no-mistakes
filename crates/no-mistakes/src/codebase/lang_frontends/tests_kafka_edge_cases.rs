use super::tests_kafka::{source, welcome};
use crate::codebase::lang_frontends::kafka::{extract_kafka_topics_for, KafkaFile};
use std::path::Path;

#[test]
fn kafka_file_kind_rejects_templates_concatenation_and_foreign_subscribe() {
    assert_eq!(
        extract_kafka_topics_for("$producer->newTopic('mail.$tenant');", KafkaFile::Php).0,
        vec!["mail.$tenant".to_string()]
    );
    assert!(
        extract_kafka_topics_for("$producer->newTopic(\"mail.$tenant\");", KafkaFile::Php)
            .0
            .is_empty()
    );
    let kotlin = "ProducerRecord(\"mail.$tenant\", null)";
    assert!(
        extract_kafka_topics_for(kotlin, KafkaFile::from_path(Path::new("publish.kt")))
            .0
            .is_empty()
    );
    assert_eq!(
        extract_kafka_topics_for(kotlin, KafkaFile::from_path(Path::new("Publish.java"))).0,
        vec!["mail.$tenant".to_string()]
    );
    let ruby_shape = "client.subscribe(\"mail.welcome\")";
    assert!(
        extract_kafka_topics_for(ruby_shape, KafkaFile::from_path(Path::new("worker.ts")))
            .1
            .is_empty()
    );
    assert_eq!(
        extract_kafka_topics_for(ruby_shape, KafkaFile::from_path(Path::new("worker.rb"))).1,
        welcome()
    );
    let rust_array =
        "consumer.subscribe(&[topic_for(\"tenant\")]);\nconsumer.subscribe(&[\"mail.welcome\"]);";
    assert_eq!(
        extract_kafka_topics_for(rust_array, KafkaFile::Rust).1,
        welcome()
    );
    assert!(
        extract_kafka_topics_for("FutureRecord::to(\"mail.\nwelcome\")", KafkaFile::Rust)
            .0
            .is_empty()
    );
    let concatenated = "producer.send({ topic: \"mail.\" + tenant });\nconsumer.subscribe({ topic: \"mail.\" + name });\nproducer.send({ topic: \"mail.welcome\" });";
    let (produces, consumes) = extract_kafka_topics_for(concatenated, KafkaFile::Shared);
    assert_eq!(produces, welcome());
    assert!(consumes.is_empty());
    assert!(extract_kafka_topics_for(
        "$consumer->subscribe([\"mail.$tenant\"]);",
        KafkaFile::from_path(Path::new("listen.php")),
    )
    .1
    .is_empty());
    assert!(extract_kafka_topics_for(
        "consumer.subscribe(listOf(\"mail.$tenant\"))",
        KafkaFile::from_path(Path::new("listen.kt")),
    )
    .1
    .is_empty());
}

fn saved_go_kafka_client(name: &str) -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

#[test]
fn go_outer_topic_ignores_nested_strings_and_suffixed_types() {
    let before =
        "sarama.ProducerMessage{Metadata: metadata{Topic: \"audit\"}, Topic: \"mail.welcome\"}";
    let after =
        "sarama.ProducerMessage{Topic: \"mail.welcome\", Metadata: metadata{Topic: \"audit\"}}";
    let quoted_brace = "ProducerMessage{Note: \"\\\"}\", Topic: \"mail.welcome\"}";
    let raw_str = "s := `Writer{Topic: \"ghost\"}`\nw := kafka.Writer{Topic: \"mail.welcome\"}";
    let raw_url = "s := `https://host`\nw := kafka.Writer{Topic: \"mail.welcome\"}";
    let suffixed = "var w *kafka.Writer\nAuditWriter{Topic: \"audit\"}\nkafka.Writer{MyTopic: \"x\", TopicName: \"y\", Topic, Topic: topicVar, Topic: \"\", Topic: \"a\nb\", Note: 'x', Topic: \"mail.welcome\"}";
    let unclosed = "kafka.Writer{Topic: \"mail.welcome\"}\n_ = \"unterminated";
    for source in [
        before,
        after,
        quoted_brace,
        raw_str,
        raw_url,
        suffixed,
        unclosed,
    ] {
        assert_eq!(
            extract_kafka_topics_for(source, KafkaFile::from_path(Path::new("publish.go"))).0,
            welcome(),
            "{source}"
        );
    }
}

#[test]
fn named_produce_stays_language_specific() {
    let source = super::tests_kafka::source("kafka-languages/regressions", "dart/balanced.dart");
    assert!(extract_kafka_topics_for(&source, KafkaFile::Shared)
        .0
        .is_empty());
}

#[test]
fn rust_arrays_lifetimes_and_php_multiline_quotes_keep_expected_topics() {
    let rust_regex = "consumer.subscribe(&[\"^mail.*\", \"mail.#{tenant}\", \"\", \"a\"\"b\", \"a\nb\", \"mail.welcome\"]);";
    assert_eq!(
        extract_kafka_topics_for(rust_regex, KafkaFile::from_path(Path::new("listen.rs"))).1,
        welcome()
    );
    let php_multiline = "$body = 'first\n\"';\n// producer.send(\"ghost\");\n$producer->newTopic(\"mail.welcome\");";
    assert_eq!(
        extract_kafka_topics_for(php_multiline, KafkaFile::from_path(Path::new("send.php"))).0,
        welcome()
    );
    let rust_lifetime = "fn publish<'a>(topic: &'a str) {\nlet q = '\\'';\n// FutureRecord::to(\"ghost\")\nlet _ = FutureRecord::to(\"mail.welcome\");\n}";
    assert_eq!(
        extract_kafka_topics_for(rust_lifetime, KafkaFile::from_path(Path::new("publish.rs"))).0,
        welcome()
    );
}

#[test]
fn elixir_and_php_concatenated_topics_produce_no_edge() {
    for (source, path) in [
        (
            ":brod.produce_sync(client, \"mail.\" <> tenant, 0, \"\", \"v\")",
            "p.ex",
        ),
        (
            ":brod.subscribe(client, self(), \"mail.\" <> tenant, [])",
            "c.ex",
        ),
        ("$producer->newTopic(\"mail.\" . $tenant);", "p.php"),
        ("$producer->newTopic(\"mail.\".$tenant);", "p.php"),
    ] {
        let (produces, consumes) =
            extract_kafka_topics_for(source, KafkaFile::from_path(Path::new(path)));
        assert!(produces.is_empty() && consumes.is_empty(), "{source}");
    }
}

#[path = "tests_kafka_escaped_literals.rs"]
mod escaped_literals;

#[test]
fn kafka_ruby_producer_uses_only_the_final_provable_topic() {
    let input = source("kafka-languages/regressions", "ruby/keyword-order.rb");
    let (produces, consumes) = extract_kafka_topics_for(&input, KafkaFile::Ruby);
    assert_eq!(
        produces,
        [
            "ruby.empty_key",
            "ruby.escaped_key",
            "ruby.explicit_last",
            "ruby.literal_last",
            "ruby.nested_last",
            "ruby.nil_splat",
            "ruby.other_keyword",
            "ruby.quoted_last",
        ]
    );
    assert!(consumes.is_empty());
}
