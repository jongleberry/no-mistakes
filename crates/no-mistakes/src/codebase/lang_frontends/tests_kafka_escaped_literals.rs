use super::{extract_kafka_topics_for, source, KafkaFile, Path};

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
