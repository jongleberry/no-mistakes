use super::{dedup, extract_kafka_topics_for, KafkaFile};
use crate::codebase::lang_frontends::{kafka_go_imports, kafka_ts, source_text::SourceLanguage};
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

#[derive(Default)]
pub(crate) struct Topics {
    pub produces: Vec<String>,
    pub consumes: Vec<String>,
    pub consumer_lines: std::collections::BTreeMap<String, usize>,
    pub unresolved: Vec<(usize, String)>,
}

pub(crate) fn scan_file(
    path: &Path,
    sources: &SourceStore,
    packages: &mut crate::codebase::lang_frontends::GoPackages<'_>,
) -> Option<Topics> {
    let source = SourceStore::read_any_encoding(Some(sources), path)
        .map_err(|error| sources.record_unread_source(path, SourceLanguage::Queue, &error))
        .ok()?;
    let file = KafkaFile::from_path(path);
    let mut topics = Topics::default();
    (topics.produces, topics.consumes) = match file {
        KafkaFile::TypeScript => {
            let facts = kafka_ts::extract_from_source(&source, path);
            (facts.produces, facts.consumes)
        }
        KafkaFile::Go if !kafka_go_imports::legacy_candidate(&source) => Default::default(),
        _ => extract_kafka_topics_for(&source, file),
    };
    if matches!(file, KafkaFile::Go) {
        kafka_go_imports::extend(path, sources, &source, &mut topics, packages);
        dedup(&mut topics.produces);
        dedup(&mut topics.consumes);
    }
    Some(topics)
}
