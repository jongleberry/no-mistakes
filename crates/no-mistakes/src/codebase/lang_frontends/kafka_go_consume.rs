use super::kafka::KafkaFile;
use super::kafka_go_imports::GoKafkaImports;
use super::kafka_literals::push_quoted_block;
use super::kafka_match::CodePattern;
use super::kafka_topic_text::{bare_subscribe_literal, go_raw_topic, DollarScope};
use std::sync::OnceLock;

pub(super) fn extend_consumes(
    consumes: &mut Vec<String>,
    source: &str,
    code: &str,
    imports: &GoKafkaImports<'_>,
) {
    push_quoted_block(consumes, source, code, go_subscribe_re(), KafkaFile::Go);
    if imports.has_kafka_go {
        push_quoted_block(consumes, source, code, go_group_topics_re(), KafkaFile::Go);
    }
    if !imports.kgo_aliases.is_empty() {
        push_go_kgo_consume(consumes, source, code, &imports.kgo_aliases);
    }
    if imports.has_confluent {
        push_go_single_subscribe(consumes, source, code);
    }
}

fn push_go_kgo_consume(values: &mut Vec<String>, source: &str, code: &str, aliases: &[&str]) {
    for (_, cap) in go_kgo_consume_re().captures(source, code) {
        let Some(alias) = cap.get(1).map(|m| m.as_str()) else {
            continue;
        };
        if !aliases.contains(&alias) {
            continue;
        }
        let block = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        for element in block.split(',') {
            if let Some(literal) = go_topic_element(element.trim()) {
                values.push(literal);
            }
        }
    }
}

fn push_go_single_subscribe(values: &mut Vec<String>, source: &str, code: &str) {
    for (_, cap) in go_single_subscribe_re().captures(source, code) {
        let Some(element) = cap.get(1).map(|m| m.as_str().trim()) else {
            continue;
        };
        if let Some(literal) = go_topic_element(element) {
            values.push(literal);
        }
    }
}

fn go_topic_element(element: &str) -> Option<String> {
    if element.starts_with('`') {
        go_raw_topic(element).filter(|t| !t.starts_with('^') && !t.contains('*'))
    } else {
        bare_subscribe_literal(element, DollarScope::None)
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
    RE.get_or_init(|| CodePattern::new(r"\b([A-Za-z_]\w*)\.ConsumeTopics\(", r#"([^)]*)"#))
}

fn go_single_subscribe_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"\bSubscribe\(", r#"\s*([^,)\r\n]+)"#))
}
