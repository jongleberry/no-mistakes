use super::{extract_kafka_topics_for, source, KafkaFile, Path};

#[test]
fn incomplete_or_nested_syntax_does_not_invent_topics() {
    for (fixture, file, expected) in [
        (
            "shared-nested-operation.txt",
            KafkaFile::Shared,
            "mail.welcome",
        ),
        ("go/truncated.go", KafkaFile::Go, "before.incomplete"),
        ("go/missing-value.go", KafkaFile::Go, "before.missing_value"),
        ("php/dollar-topics.php", KafkaFile::Php, "php.literal.$1"),
    ] {
        let input = source("kafka-languages/regressions", fixture);
        assert_eq!(
            extract_kafka_topics_for(&input, file),
            (vec![expected.to_owned()], Vec::new()),
            "{fixture}"
        );
    }
}

#[test]
fn kafka_escaped_producer_topics_match_literal_consumers() {
    for (file, expected) in [
        (
            "dart/escaped-topics.dart",
            &[
                "$orders",
                "hash.#{tenant}",
                "hash.raw.#{tenant}",
                "hash.triple.#{tenant}",
                "map.empty_key",
                "map.last",
                "map.typed_keys",
                "orders",
                "quoted.\"",
                "raw.\\x65",
                "shipped",
                "triple",
            ][..],
        ),
        (
            "ruby/escaped-topics.rb",
            &[
                "cafe",
                "café",
                "hash.#tag",
                "octal",
                "orders",
                "ruby.other_keys",
                "ruby.typed_keys",
                "shipped",
                "single.'quote",
                "single.\\path",
                "single.\\x65",
                "space. value",
            ],
        ),
        (
            "rust/escaped-topics.rs",
            &[
                "generic.method",
                "generic.receiver",
                "orders",
                "raw.\\x65",
                "raw.macro",
                "raw.method",
                "shipped",
            ],
        ),
    ] {
        let input = source("kafka-languages/regressions", file);
        let (produces, consumes) =
            extract_kafka_topics_for(&input, KafkaFile::from_path(Path::new(file)));
        assert_eq!(produces, expected, "{file}");
        assert_eq!(consumes, ["orders"], "{file}");
    }
}
