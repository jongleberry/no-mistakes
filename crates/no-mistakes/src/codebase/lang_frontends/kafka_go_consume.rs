use super::kafka::KafkaFile;
use super::kafka_literals::push_quoted_block;
use super::kafka_match::CodePattern;
use super::kafka_topic_text::{bare_subscribe_literal, go_raw_topic, DollarScope};
use std::sync::OnceLock;

pub(super) fn extend_consumes(consumes: &mut Vec<String>, source: &str, code: &str) {
    push_quoted_block(consumes, source, code, go_subscribe_re(), KafkaFile::Go);
    push_quoted_block(consumes, source, code, go_group_topics_re(), KafkaFile::Go);
    push_quoted_block(consumes, source, code, go_kgo_consume_re(), KafkaFile::Go);
    push_go_single_subscribe(consumes, source, code);
}

fn push_go_single_subscribe(values: &mut Vec<String>, source: &str, code: &str) {
    for (_, cap) in go_single_subscribe_re().captures(source, code) {
        let Some(element) = cap.get(1).map(|m| m.as_str().trim()) else {
            continue;
        };
        let topic = if element.starts_with('`') {
            go_raw_topic(element).filter(|t| !t.starts_with('^') && !t.contains('*'))
        } else {
            bare_subscribe_literal(element, DollarScope::None)
        };
        if let Some(literal) = topic {
            values.push(literal);
        }
    }
}

fn go_subscribe_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"SubscribeTopics\(", r#"\s*\[\]string\s*\{([^}]*)\}"#))
}

fn go_group_topics_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"\bGroupTopics\s*:\s*", r#"\s*\[\]string\s*\{([^}]*)\}"#))
}

fn go_kgo_consume_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"\bkgo\.ConsumeTopics\(", r#"([^)]*)"#))
}

fn go_single_subscribe_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"\bSubscribe\(", r#"\s*([^,)\r\n]+)"#))
}
