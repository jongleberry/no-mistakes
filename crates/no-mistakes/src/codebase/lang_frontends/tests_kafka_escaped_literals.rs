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

#[test]
fn kafka_literal_boundaries_reject_missing_quotes() {
    use crate::codebase::lang_frontends::kafka_topic_text::{
        go_raw_topic, static_topic, DollarScope,
    };

    let input = source("kafka-languages/regressions", "go/raw-literal-recovery.txt");
    for row in input.lines() {
        let (kind, literal) = row.split_once('|').unwrap();
        let (literal, expected) = literal
            .split_once('|')
            .map_or((literal, None), |(literal, value)| (literal, Some(value)));
        let actual = match kind {
            "raw" => go_raw_topic(literal),
            "quoted" => static_topic(literal, DollarScope::None),
            _ => panic!("unknown fixture kind {kind}"),
        };
        assert_eq!(actual.as_deref(), expected, "{literal:?}");
    }
}

#[test]
fn malformed_kafka_literals_do_not_hide_a_valid_sibling_call() {
    for (file, expected) in [
        ("dart/decoder-recovery.dart", "dart.control"),
        ("ruby/decoder-recovery.rb", "ruby.control"),
    ] {
        let input = source("kafka-languages/regressions", file);
        let (produces, consumes) =
            extract_kafka_topics_for(&input, KafkaFile::from_path(Path::new(file)));
        assert_eq!(produces, [expected], "{file}");
        assert!(consumes.is_empty(), "{file}");
    }
}

#[test]
fn unproven_capture_boundaries_do_not_become_kafka_topics() {
    use crate::codebase::lang_frontends::kafka_topic_text::{
        closed_literal, complete_topic, DollarScope,
    };

    let input = source(
        "kafka-languages/regressions",
        "captured-topic-boundaries.txt",
    );
    let mut results = Vec::new();
    for case in input.lines() {
        let (start, rest) = case.split_once('|').unwrap();
        let (end, text) = rest.split_once('|').unwrap();
        let start: usize = start.parse().unwrap();
        let end: usize = end.parse().unwrap();
        if start == 0 {
            assert_eq!(complete_topic(text, start, end, &text[start..end]), None);
        }
        results.push(closed_literal(
            text,
            start,
            end,
            &text[start..end],
            DollarScope::None,
        ));
    }
    assert_eq!(
        results,
        [
            None,
            None,
            Some("topic".to_owned()),
            None,
            None,
            Some("topic".to_owned()),
            None,
        ]
    );
}

#[test]
fn rust_comment_mask_keeps_an_incomplete_lifetime_at_end_of_file() {
    let input = source("kafka-languages/regressions", "rust/incomplete-lifetime.rs");
    let stripped =
        crate::codebase::lang_frontends::strip::strip_comments_keep_strings_rust(input.trim_end());
    assert_eq!(stripped, "fn value<'a \n");
}
