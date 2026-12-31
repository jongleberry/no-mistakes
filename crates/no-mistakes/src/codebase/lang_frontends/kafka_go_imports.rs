use regex::Regex;
use std::sync::OnceLock;

const KAFKA_GO_PATH: &str = "github.com/segmentio/kafka-go";
const FRANZ_GO_PATH: &str = "github.com/twmb/franz-go/pkg/kgo";
const CONFLUENT_PREFIX: &str = "github.com/confluentinc/confluent-kafka-go";

#[derive(Default)]
pub(super) struct GoKafkaImports<'a> {
    pub(super) has_kafka_go: bool,
    pub(super) kafka_go_aliases: Vec<&'a str>,
    pub(super) kgo_aliases: Vec<&'a str>,
    pub(super) has_confluent: bool,
}

impl<'a> GoKafkaImports<'a> {
    pub(super) fn extract(source: &'a str, code: &str) -> Self {
        let mut imports = Self::default();
        for cap in go_import_block_re().captures_iter(code) {
            if let Some(block) = cap.get(1) {
                imports.record_entries(&source[block.start()..block.end()]);
            }
        }
        for matched in go_single_import_re().find_iter(code) {
            imports.record_entries(&source[matched.start()..matched.end()]);
        }
        imports
    }

    fn record_entries(&mut self, slice: &'a str) {
        for cap in go_import_spec_re().captures_iter(slice) {
            let alias = cap.get(1).map(|m| m.as_str());
            let Some(path) = cap.get(2).or_else(|| cap.get(3)).map(|m| m.as_str()) else {
                continue;
            };
            let usable_alias = alias.filter(|name| *name != "_" && *name != ".");
            if path == KAFKA_GO_PATH {
                self.has_kafka_go = true;
                push_unique(&mut self.kafka_go_aliases, usable_alias.unwrap_or("kafka"));
            } else if path == FRANZ_GO_PATH {
                push_unique(&mut self.kgo_aliases, usable_alias.unwrap_or("kgo"));
            } else if is_confluent_path(path) {
                self.has_confluent = true;
            }
        }
    }
}

fn push_unique<'a>(aliases: &mut Vec<&'a str>, alias: &'a str) {
    if !aliases.contains(&alias) {
        aliases.push(alias);
    }
}

fn is_confluent_path(path: &str) -> bool {
    if path == format!("{CONFLUENT_PREFIX}/kafka") {
        return true;
    }
    path.strip_prefix(&format!("{CONFLUENT_PREFIX}/v"))
        .and_then(|rest| rest.strip_suffix("/kafka"))
        .is_some_and(|version| !version.is_empty() && version.bytes().all(|b| b.is_ascii_digit()))
}

fn go_import_block_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)\bimport\s*\((.*?)\)").expect("go import block"))
}

fn go_single_import_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)^\s*import\s+(?:(?:[A-Za-z_]\w*|\.)\s+)?(?:"[^"]*"|`[^`]*`)"#)
            .expect("go single import")
    })
}

fn go_import_spec_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)(?:^|\s)(?:([A-Za-z_]\w*|\.)\s+)?(?:"([^"]+)"|`([^`]+)`)"#)
            .expect("go import spec")
    })
}
