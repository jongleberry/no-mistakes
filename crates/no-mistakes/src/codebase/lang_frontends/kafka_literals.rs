use super::kafka::KafkaFile;
use super::kafka_go_record::go_outer_topic_spans;
use super::kafka_match::CodePattern;
use super::kafka_topic_text::{bare_subscribe_literal, closed_literal, go_raw_topic, DollarScope};
use std::sync::OnceLock;

// Static shapes from docs/feature-parity.md. Runtime topics and regex subscriptions stay unmatched.
pub(super) fn extend_topics(
    source: &str,
    code: &str,
    file: KafkaFile,
    produces: &mut Vec<String>,
    consumes: &mut Vec<String>,
) {
    match file {
        KafkaFile::Go => {
            push_go_records(produces, source);
            push_quoted_block(consumes, source, code, go_subscribe_re(), file);
        }
        KafkaFile::Php => {
            push_group(produces, source, code, php_topic_re(), file.dollar_scope());
        }
        KafkaFile::Java | KafkaFile::Kotlin => {
            push_group(
                produces,
                source,
                code,
                java_record_re(),
                file.dollar_scope(),
            );
            push_quoted_block(consumes, source, code, java_subscribe_re(), file);
        }
        KafkaFile::Elixir => {
            push_group(
                produces,
                source,
                code,
                elixir_produce_re(),
                file.dollar_scope(),
            );
            push_group(
                consumes,
                source,
                code,
                elixir_subscribe_re(),
                file.dollar_scope(),
            );
        }
        KafkaFile::Ruby => {
            push_group(
                consumes,
                source,
                code,
                ruby_subscribe_re(),
                file.dollar_scope(),
            );
        }
        KafkaFile::Shared
        | KafkaFile::TypeScript
        | KafkaFile::Rust
        | KafkaFile::Dart
        | KafkaFile::CSharp
        | KafkaFile::Swift => {}
    }
}

fn push_go_records(values: &mut Vec<String>, source: &str) {
    for (start, end) in go_outer_topic_spans(source) {
        let text = &source[start..end];
        if let Some(literal) = if source[..start].ends_with('`') {
            super::kafka_topic_text::complete_topic(source, start, end, text)
        } else {
            closed_literal(source, start, end, text, DollarScope::None)
        } {
            values.push(literal);
        }
    }
}

fn push_group(
    values: &mut Vec<String>,
    source: &str,
    code: &str,
    re: &CodePattern,
    dollar_scope: DollarScope,
) {
    for (offset, cap) in re.captures(source, code) {
        let Some(topic) = cap.get(1) else {
            continue;
        };
        if let Some(literal) = closed_literal(
            source,
            offset + topic.start(),
            offset + topic.end(),
            topic.as_str(),
            dollar_scope,
        ) {
            values.push(literal);
        }
    }
}

fn push_quoted_block(
    values: &mut Vec<String>,
    source: &str,
    code: &str,
    re: &CodePattern,
    file: KafkaFile,
) {
    for (_, cap) in re.captures(source, code) {
        let block = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        for element in block.split(',') {
            let element = element.trim();
            let topic = if matches!(file, KafkaFile::Go) && element.starts_with('`') {
                go_raw_topic(element)
                    .filter(|topic| !topic.starts_with('^') && !topic.contains('*'))
            } else {
                bare_subscribe_literal(element, file.dollar_scope())
            };
            if let Some(literal) = topic {
                values.push(literal);
            }
        }
    }
}

fn php_topic_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"\bnewTopic\s*\(", r#"\s*["']([^"'\r\n]+)["']"#))
}

fn java_record_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| {
        CodePattern::new(
            r"\bProducerRecord",
            r#"\s*(?:<[^>\n]*>)?\s*\(\s*["']([^"'\r\n]+)["']"#,
        )
    })
}

fn elixir_produce_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| {
        CodePattern::new(
            r":brod\.produce_sync\(",
            r#"\s*[^,\n]+,\s*["']([^"'\r\n]+)["']"#,
        )
    })
}

fn go_subscribe_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"SubscribeTopics\(", r#"\s*\[\]string\s*\{([^}]*)\}"#))
}

fn ruby_subscribe_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"\bsubscribe\(", r#"\s*["']([^"'\r\n]+)["']"#))
}

fn java_subscribe_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| {
        CodePattern::new(
            r"subscribe\s*\(",
            r"\s*(?:List\s*\.\s*of|Arrays\s*\.\s*asList|Collections\s*\.\s*singletonList|listOf)\s*\(([^)]*)\)",
        )
    })
}

fn elixir_subscribe_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| {
        CodePattern::new(
            r":brod\.subscribe\(",
            r#"\s*[^,\n]+,\s*[^,\n]+,\s*["']([^"'\r\n]+)["']"#,
        )
    })
}

pub(super) fn kafka_object_produce_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| {
        CodePattern::new(
            r"(?:\.|#)\s*send\s*\(",
            r#"\s*\{[^}]*topic\s*:\s*["']([^"'\r\n]+)["']"#,
        )
    })
}

pub(super) fn kafka_produce_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| {
        CodePattern::new(
            r"(?:\.|#)\s*send\s*\(",
            r#"\s*(?:\{[^}]*topic\s*:\s*["']([^"'\r\n]+)["']|["']([^"'\r\n]+)["'])"#,
        )
    })
}
