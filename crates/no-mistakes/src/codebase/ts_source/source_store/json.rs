use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;

#[doc(hidden)]
pub use no_mistakes_ts_analysis::source_access::{JsonLoadError, JsonParseOutcome};

impl super::SourceStore {
    #[doc(hidden)]
    pub fn parse_json_path(&self, path: &std::path::Path) -> JsonParseOutcome {
        let path = crate::codebase::ts_source::normalize_discovery_path(path);
        let cell = super::once_lock_slot(&self.json_parses, path.clone());
        self.increment("manifest.requests", 1);
        let parsed = std::cell::Cell::new(false);
        let result = cell
            .get_or_init(|| {
                parsed.set(true);
                self.json_parse_count
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.increment("manifest.parses", 1);
                match self.read_path(&path) {
                    // Package managers accept one BOM; retain the exact cached source.
                    Ok(source) => {
                        serde_json::from_str(source.strip_prefix('\u{FEFF}').unwrap_or(&source))
                            .map(Arc::new)
                            .map_err(|error| {
                                self.increment("manifest.errors", 1);
                                JsonLoadError::Syntax(Arc::new(error))
                            })
                    }
                    Err(error) => {
                        self.increment("manifest.errors", 1);
                        Err(JsonLoadError::Io(error))
                    }
                }
            })
            .clone();
        if !parsed.get() {
            self.increment("manifest.cache_hits", 1);
        }
        result
    }

    #[doc(hidden)]
    pub fn json_parse_count(&self) -> usize {
        self.json_parse_count
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

type TaskConfig = Result<Arc<Value>, String>;
pub(super) type TaskConfigSlots = dashmap::DashMap<PathBuf, Arc<OnceLock<TaskConfig>>>;

impl super::SourceStore {
    // Turbo and Nx allow JSONC, so strict manifest parses cannot serve these requests.
    pub(crate) fn task_config(&self, path: &Path, normalized: &str) -> TaskConfig {
        let slots = self.task_configs.get_or_init(Default::default);
        let cell = super::once_lock_slot(slots, path.to_owned());
        cell.get_or_init(|| {
            let source = self
                .read_source_path(path)
                .map_err(|err| format!("failed to read `{normalized}`: {err}"))?;
            let parsed = jsonc_parser::parse_to_serde_value(&source, &Default::default())
                .map_err(|err| format!("failed to parse JSONC `{normalized}`: {err}"))?;
            match parsed {
                Some(Value::Object(map)) => Ok(Arc::new(Value::Object(map))),
                Some(_) => Err(format!("expected JSON object at root of `{normalized}`")),
                None => Err(format!("empty JSON document in `{normalized}`")),
            }
        })
        .clone()
    }
}
