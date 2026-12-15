use no_mistakes_ts_analysis::ts_resolver::normalize_path;
use std::path::{Path, PathBuf};

pub fn fixture_path(parts: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.extend(["..", "..", "test-cases"]);
    if parts.len() >= 2 {
        path.push(parts[0]);
        path.push(parts[1]);
        path.push("fixture");
        path.extend(&parts[2..]);
    } else {
        path.extend(parts);
    }
    normalize_path(&path)
}

pub fn fixture_source(parts: &[&str]) -> String {
    std::fs::read_to_string(fixture_path(parts)).expect("fixture should be readable")
}

#[derive(Default)]
pub struct CountingSourceAccess {
    reads: std::sync::atomic::AtomicUsize,
    cache: std::sync::Mutex<std::collections::HashMap<PathBuf, std::sync::Arc<str>>>,
}

impl CountingSourceAccess {
    pub fn physical_read_count(&self) -> usize {
        self.reads.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl no_mistakes_ts_analysis::source_access::SourceAccess for CountingSourceAccess {
    fn read_path(&self, path: &Path) -> no_mistakes_ts_analysis::source_access::SourceReadOutcome {
        if let Some(cached) = self.cache.lock().unwrap().get(path).cloned() {
            return Ok(cached);
        }
        self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let content: std::sync::Arc<str> = std::fs::read_to_string(path)
            .map_err(std::sync::Arc::new)?
            .into();
        self.cache
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), content.clone());
        Ok(content)
    }

    fn read_source_path(
        &self,
        path: &Path,
    ) -> no_mistakes_ts_analysis::source_access::SourceReadOutcome {
        self.read_path(path)
    }

    fn parse_json_path(
        &self,
        path: &Path,
    ) -> no_mistakes_ts_analysis::source_access::JsonParseOutcome {
        let text = self
            .read_path(path)
            .map_err(no_mistakes_ts_analysis::source_access::JsonLoadError::Io)?;
        let value = serde_json::from_str(&text).map_err(|e| {
            no_mistakes_ts_analysis::source_access::JsonLoadError::Syntax(std::sync::Arc::new(e))
        })?;
        Ok(std::sync::Arc::new(value))
    }
}
