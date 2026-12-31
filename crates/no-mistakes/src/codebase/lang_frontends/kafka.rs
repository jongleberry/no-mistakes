use super::kafka_match::CodePattern;
use super::kafka_topic_text::DollarScope;
use super::source_text::SourceLanguage;
use crate::codebase::ts_source::SourceStore;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub(crate) enum KafkaFile {
    Go,
    Rust,
    Ruby,
    Php,
    Java,
    Kotlin,
    Elixir,
    Dart,
    CSharp,
    Swift,
    TypeScript,
    Shared,
}

impl KafkaFile {
    pub(crate) fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("go") => Self::Go,
            Some("rs") => Self::Rust,
            Some("rb") => Self::Ruby,
            Some("php") => Self::Php,
            Some("java") => Self::Java,
            Some("kt" | "kts") => Self::Kotlin,
            Some("ex" | "exs") => Self::Elixir,
            Some("dart") => Self::Dart,
            Some("cs") => Self::CSharp,
            Some("swift") => Self::Swift,
            Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs") => Self::TypeScript,
            _ => Self::Shared,
        }
    }

    pub(super) fn dollar_scope(self) -> DollarScope {
        match self {
            Self::Php | Self::Kotlin => DollarScope::DoubleQuote,
            Self::Dart => DollarScope::AnyQuote,
            _ => DollarScope::None,
        }
    }

    fn strip(self, source: &str) -> String {
        match self {
            Self::Go => super::strip::strip_comments_keep_strings_go(source),
            _ => super::strip::strip_comments_keep_strings(source),
        }
    }
}

pub(crate) fn extract_kafka_topics_for(
    source: &str,
    file: KafkaFile,
) -> (Vec<String>, Vec<String>) {
    match file {
        KafkaFile::CSharp => return super::kafka_csharp::extract(source),
        KafkaFile::Swift => return super::kafka_swift::extract(source),
        KafkaFile::TypeScript => {
            let facts = super::kafka_ts::extract_from_source(source, Path::new("kafka.tsx"));
            return (facts.produces, facts.consumes);
        }
        _ => {}
    }
    // The Ruby grammar also ends block comments at longer names starting with "=end".
    let ruby_source = matches!(file, KafkaFile::Ruby)
        .then(|| super::kafka_ruby_keywords::blank_ruby_block_comments(source));
    let source = ruby_source.as_deref().unwrap_or(source);
    let super::kafka_named_produce::Scan {
        source,
        code,
        mut produces,
        consumes: parsed_consumes,
    } = prepare_source(source, file);
    produces.extend(extract_named(
        &source,
        &code,
        super::kafka_literals::kafka_produce_re(),
        file.dollar_scope(),
    ));
    let mut consumes = extract_kafka_consumes(&source, &code, file.dollar_scope());
    super::kafka_literals::extend_topics(&source, &code, file, &mut produces, &mut consumes);
    if matches!(file, KafkaFile::Ruby | KafkaFile::Dart | KafkaFile::Rust) {
        consumes.retain(|topic| !topic.contains('\\'));
    }
    consumes.extend(parsed_consumes);
    dedup(&mut produces);
    dedup(&mut consumes);
    (produces, consumes)
}

fn prepare_source(source: &str, file: KafkaFile) -> super::kafka_named_produce::Scan {
    let scan = if matches!(file, KafkaFile::Rust) {
        Some(super::kafka_rust_records::scan(source))
    } else {
        super::kafka_named_produce::scan_source(source, file)
    };
    if let Some(scan) = scan {
        return scan;
    }
    let stripped = file.strip(source);
    let code = if matches!(
        file,
        KafkaFile::Shared | KafkaFile::Kotlin | KafkaFile::Elixir
    ) {
        stripped.clone()
    } else {
        super::strip::mask_strings_with_backticks(&stripped, !matches!(file, KafkaFile::Go))
    };
    super::kafka_named_produce::Scan {
        source: stripped,
        code,
        produces: Vec::new(),
        consumes: Vec::new(),
    }
}

pub fn topic_identity(cluster: Option<&str>, topic: &str) -> String {
    match cluster.filter(|value| !value.is_empty()) {
        Some(cluster) => format!("{cluster}:{topic}"),
        None => topic.to_string(),
    }
}

pub(crate) fn scan_file(path: &Path, sources: &SourceStore) -> Option<(Vec<String>, Vec<String>)> {
    let source = SourceStore::read_any_encoding(Some(sources), path)
        .map_err(|error| sources.record_unread_source(path, SourceLanguage::Queue, &error))
        .ok()?;
    let file = KafkaFile::from_path(path);
    Some(match file {
        KafkaFile::TypeScript => {
            let facts = super::kafka_ts::extract_from_source(&source, path);
            (facts.produces, facts.consumes)
        }
        _ => extract_kafka_topics_for(&source, file),
    })
}

fn dedup(values: &mut Vec<String>) {
    values.sort();
    values.dedup();
}

fn extract_named(source: &str, code: &str, re: &CodePattern, scope: DollarScope) -> Vec<String> {
    let mut values: Vec<String> = re
        .captures(source, code)
        .filter_map(|(offset, cap)| {
            let matched = cap.iter().skip(1).flatten().next()?;
            let (start, end) = (offset + matched.start(), offset + matched.end());
            super::kafka_topic_text::closed_literal(source, start, end, matched.as_str(), scope)
        })
        .collect();
    values.sort();
    values.dedup();
    values
}

fn extract_kafka_consumes(source: &str, code: &str, dollar_scope: DollarScope) -> Vec<String> {
    let mut values = extract_named(source, code, kafka_consume_re(), dollar_scope);
    for (_, cap) in kafka_consume_array_re().captures(source, code) {
        let borrowed = cap.get(1).is_some();
        let block = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        for element in block.split(',') {
            let element = element.trim();
            let literal = if borrowed {
                super::kafka_topic_text::bare_subscribe_literal(element, dollar_scope)
            } else {
                super::kafka_topic_text::quoted_element(element, dollar_scope)
            };
            if let Some(literal) = literal {
                values.push(literal);
            }
        }
    }
    values.sort();
    values.dedup();
    values
}

fn kafka_consume_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| {
        CodePattern::new(
            r"subscribe\s*\(",
            r#"\s*\{[^}]*topic\s*:\s*["']([^"'\r\n]+)["']"#,
        )
    })
}

fn kafka_consume_array_re() -> &'static CodePattern {
    static RE: OnceLock<CodePattern> = OnceLock::new();
    RE.get_or_init(|| CodePattern::new(r"subscribe\s*\(", r#"\s*(&)?\s*\[([^\]]*)\]"#))
}
