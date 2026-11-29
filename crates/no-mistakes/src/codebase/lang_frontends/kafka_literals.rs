use super::kafka::KafkaFile;
use super::kafka_go_record::go_outer_topic_spans;
use super::kafka_topic_text::{bare_subscribe_literal, closed_literal, go_raw_topic, DollarScope};
use regex::{Captures, Regex};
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
        KafkaFile::Shared | KafkaFile::Rust | KafkaFile::Dart => {}
    }
}

pub(super) fn code_captures<'a>(
    pattern: &'a Regex,
    source: &'a str,
    code: &'a str,
) -> impl Iterator<Item = Captures<'a>> {
    let mut offset = 0;
    std::iter::from_fn(move || {
        while let Some(captures) = pattern.captures_at(source, offset) {
            let matched = captures.get(0).expect("whole match");
            let start = matched.start();
            if code.as_bytes()[start] == source.as_bytes()[start] {
                offset = matched.end();
                return Some(captures);
            }
            offset = start
                + source[start..]
                    .chars()
                    .next()
                    .expect("match start")
                    .len_utf8();
        }
        None
    })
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
    re: &Regex,
    dollar_scope: DollarScope,
) {
    for cap in code_captures(re, source, code) {
        let Some(topic) = cap.get(1) else {
            continue;
        };
        if let Some(literal) = closed_literal(
            source,
            topic.start(),
            topic.end(),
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
    re: &Regex,
    file: KafkaFile,
) {
    for cap in code_captures(re, source, code) {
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

fn php_topic_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"\bnewTopic\(\s*["']([^"'\r\n]+)["']"#).expect("php topic"))
}

fn java_record_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"\bProducerRecord\s*(?:<[^>\n]*>)?\(\s*["']([^"'\r\n]+)["']"#)
            .expect("java record")
    })
}

fn elixir_produce_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#":brod\.produce_sync\(\s*[^,\n]+,\s*["']([^"'\r\n]+)["']"#)
            .expect("elixir produce")
    })
}

fn go_subscribe_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"SubscribeTopics\(\s*\[\]string\s*\{([^}]*)\}"#).expect("go subscribe")
    })
}

fn ruby_subscribe_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"\bsubscribe\(\s*["']([^"'\r\n]+)["']"#).expect("ruby subscribe")
    })
}

fn java_subscribe_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"subscribe\(\s*(?:List\.of|Arrays\.asList|Collections\.singletonList|listOf)\(([^)]*)\)"#,
        )
        .expect("java subscribe")
    })
}

fn elixir_subscribe_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#":brod\.subscribe\(\s*[^,\n]+,\s*[^,\n]+,\s*["']([^"'\r\n]+)["']"#)
            .expect("elixir subscribe")
    })
}
