use crate::facts::static_exports::{Access, StaticExportValues, StaticValue};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

/// Per-run cache of evaluated exports per normalized imported file path.
/// Uses a per-path `OnceLock` so concurrent rayon workers evaluate each
/// imported file at most once without holding the map lock while parsing.
#[derive(Default)]
pub struct StaticExportCache {
    files: RwLock<FxHashMap<PathBuf, Arc<OnceLock<StaticExportValues>>>>,
}

impl StaticExportCache {
    pub fn read(
        &self,
        path: &Path,
        load: impl FnOnce() -> StaticExportValues,
        exported: &str,
        access: &Access,
    ) -> Vec<StaticValue> {
        self.cell(path).get_or_init(load).read(exported, access)
    }

    fn cell(&self, path: &Path) -> Arc<OnceLock<StaticExportValues>> {
        if let Some(cell) = self
            .files
            .read()
            .unwrap_or_else(|poison| poison.into_inner())
            .get(path)
        {
            return Arc::clone(cell);
        }
        Arc::clone(
            self.files
                .write()
                .unwrap_or_else(|poison| poison.into_inner())
                .entry(path.to_path_buf())
                .or_insert_with(|| Arc::new(OnceLock::new())),
        )
    }
}

#[cfg(test)]
mod tests;
