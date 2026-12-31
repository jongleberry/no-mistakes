use super::{normalize_path, AnalysisSession, Arc, DashMap, Path, PathBuf};
use crate::codebase::lang_frontends::kafka_ts;

pub(super) type Topics = (Vec<String>, Vec<String>);
pub(super) type Cache = DashMap<PathBuf, (Arc<str>, Topics)>;

impl AnalysisSession {
    /// Retains TS/JS Kafka topics while the program is parsed so queue checks
    /// and graph edges never parse the file a second time. `path` is normalized.
    pub(super) fn retain_kafka_ts_topics(
        &self,
        path: &Path,
        source: &Arc<str>,
        program: Option<&oxc_ast::ast::Program<'_>>,
    ) {
        if kafka_ts::may_contain_kafka_call(source) {
            let found = program.map(kafka_ts::extract).unwrap_or_default();
            self.kafka_ts_topics
                .insert(path.to_path_buf(), (Arc::clone(source), found));
        }
    }

    pub(crate) fn kafka_ts_topics(&self, path: &Path, source: &Arc<str>) -> Topics {
        if !kafka_ts::may_contain_kafka_call(source) {
            return Topics::default();
        }
        let key = normalize_path(path);
        if let Some(known) = self.kafka_ts_topics.get(&key) {
            let (text, found) = known.value();
            if Arc::ptr_eq(text, source) || text == source {
                return found.clone();
            }
        }
        let found = self
            .with_recovered_program_status(path, source, |program, _, _, panicked| {
                if panicked {
                    Default::default()
                } else {
                    kafka_ts::extract(program)
                }
            })
            .unwrap_or_default();
        self.kafka_ts_topics
            .insert(key, (Arc::clone(source), found.clone()));
        // Only this lookup needed the program, so do not hold it for the request.
        crate::ast::evict_request_parse_cache_path(path);
        found
    }
}
