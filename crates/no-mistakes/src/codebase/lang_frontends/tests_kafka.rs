use crate::codebase::lang_frontends::kafka::{extract_kafka_topics_for, KafkaFile};
use std::path::{Path, PathBuf};

pub(super) fn source(root: &str, rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends")
        .join(root)
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

fn topics(root: &str, rel: &str) -> (Vec<String>, Vec<String>) {
    extract_kafka_topics_for(&source(root, rel), KafkaFile::from_path(Path::new(rel)))
}

pub(super) fn welcome() -> Vec<String> {
    vec!["mail.welcome".to_string()]
}

#[test]
fn typescript_and_python_kafka_fixtures_keep_their_topics() {
    let (produces, _) = topics("kafka-topics", "producer.ts");
    let (_, consumes) = topics("kafka-topics", "consumer.ts");
    let (python, python_consumes) = topics("kafka-topics", "producer.py");
    assert_eq!(produces, welcome());
    assert_eq!(
        consumes,
        vec![
            "mail.welcome".to_string(),
            "orders".to_string(),
            "payments".to_string()
        ]
    );
    assert_eq!(python, welcome());
    assert!(python_consumes.is_empty());
}

#[test]
fn typescript_kafka_tracks_bound_kafka_receivers_and_skips_http_or_shadowed_sends() {
    let (produces, consumes) = topics(
        "kafka-languages/regressions",
        "typescript/nest-receivers.ts",
    );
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

    let (neg_produces, neg_consumes) = topics(
        "kafka-languages/regressions",
        "typescript/non-kafka-send.ts",
    );
    assert!(neg_produces.is_empty(), "{neg_produces:?}");
    assert!(neg_consumes.is_empty(), "{neg_consumes:?}");

    let (cjs_produces, cjs_consumes) = topics(
        "kafka-languages/regressions",
        "typescript/commonjs-kafka.js",
    );
    assert_eq!(cjs_produces, vec!["order.cjs"]);
    assert!(cjs_consumes.is_empty(), "{cjs_consumes:?}");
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
fn go_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("go/produce.go", "go/consume.go");
}

#[test]
fn rust_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("rust/produce.rs", "rust/consume.rs");
}

#[test]
fn ruby_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("ruby/produce.rb", "ruby/consume.rb");
}

#[test]
fn php_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("php/produce.php", "php/consume.php");
}

#[test]
fn java_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("java/produce.java", "java/consume.java");
}

#[test]
fn kotlin_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("kotlin/produce.kt", "kotlin/consume.kt");
}

#[test]
fn elixir_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("elixir/produce.ex", "elixir/consume.ex");
}

#[test]
fn dart_kafka_literals_skip_runtime_topics_and_regex_subscriptions() {
    assert_static_pair("dart/produce.dart", "dart/consume.dart");
}

#[test]
fn kafka_extended_static_topics_from_saved_sources() {
    for (file, produced, consumed) in [
        (
            "go/raw.go",
            &["raw.go.publish"][..],
            &["raw.go.consume"][..],
        ),
        (
            "rust/raw.rs",
            &[
                "raw.rust",
                "raw.rust.generic",
                "raw.rust.hash",
                "raw.rust.macro",
                "raw.rust.repetition",
                "raw.rust.select",
            ],
            &["rust.after_raw_url"],
        ),
        ("rust/included_record.rs", &["rust.included_record"], &[]),
        (
            "ruby/balanced.rb",
            &[
                "ruby.computed_payload",
                "ruby.forwarded",
                "ruby.hash",
                "ruby.interpolation",
                "ruby.keyword_splat",
                "ruby.multiline",
                "ruby.nested_interpolation",
                "ruby.symbol_hash",
                "ruby.symbol_interpolation",
            ],
            &["mail.#{tenant}", "ruby.after_example"],
        ),
        (
            "dart/balanced.dart",
            &[
                "dart.cascade",
                "dart.chained_cascade",
                "dart.map",
                "dart.multiline",
                "dart.quoted_key",
                "dart.raw.$tenant",
                "dart.raw_map",
            ],
            &[],
        ),
        ("dart/interpolation.dart", &["mail.$1"], &[]),
        (
            "dart/template_calls.dart",
            &["dart.comment", "dart.template"],
            &[],
        ),
        ("dart/raw-mask.dart", &["dart.after_raw_string"], &[]),
        (
            "php/string.php",
            &["php.after_comment", "php.interpolation", "php.real"],
            &[],
        ),
        ("php/tagless.php", &["php.tagless"], &[]),
        ("php/template.php", &["php.template"], &[]),
        (
            "java/text-block.java",
            &["java.after_text_block"],
            &["java.comment_factory", "java.comment_qualifier"],
        ),
        ("elixir/interpolation.ex", &["elixir.interpolation"], &[]),
        ("kotlin/interpolation.kt", &["kotlin.interpolation"], &[]),
        ("python/interpolation.py", &["python.interpolation"], &[]),
    ] {
        let (producer_topics, consumer_topics) = topics("kafka-languages/regressions", file);
        assert_eq!(producer_topics, produced, "{file}");
        assert_eq!(consumer_topics, consumed, "{file}");
    }
}

#[test]
fn kafka_rust_comment_removal_preserves_raw_identifiers() {
    let source = source("kafka-languages/regressions", "rust/raw.rs");
    let code = super::strip::strip_comments_keep_strings_rust(&source);
    assert!(!code.contains("ghost.comment"));
    assert!(code.contains("let r#type ="));
    assert!(code.contains(r"FutureRecord::to('\'')"));
}

#[test]
fn kafka_shared_operations_work_in_each_concrete_file_kind() {
    let source = source("kafka-languages/regressions", "shared-operation.txt");
    for file in [
        KafkaFile::Go,
        KafkaFile::Rust,
        KafkaFile::Ruby,
        KafkaFile::Php,
        KafkaFile::Java,
        KafkaFile::Kotlin,
        KafkaFile::Elixir,
        KafkaFile::Dart,
        KafkaFile::Shared,
    ] {
        assert_eq!(
            extract_kafka_topics_for(&source, file),
            (welcome(), welcome())
        );
    }
}
