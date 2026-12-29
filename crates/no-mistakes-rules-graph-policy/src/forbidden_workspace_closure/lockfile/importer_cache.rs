use dashmap::DashMap;
use no_mistakes_core::codebase::lockfile::policy::{
    parse_bun_importers, parse_npm_importers, parse_yarn_importers, ImporterParseError,
    JsLockfileFormat, WorkspaceImporter,
};
use rustc_hash::FxBuildHasher;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[cfg(test)]
mod tests;

pub(super) type ParsedImporterResult = Result<ParsedImporters, String>;
type ParsedImporterCell = Arc<OnceLock<Arc<ParsedImporterResult>>>;
type CacheKey = (PathBuf, JsLockfileFormat);

pub(in crate::forbidden_workspace_closure) struct LockfileImporterCache {
    entries: DashMap<CacheKey, ParsedImporterCell, FxBuildHasher>,
    observer: Option<Arc<no_mistakes_core::diagnostics::InvocationObserver>>,
}

pub(super) enum ParsedImporters {
    Malformed,
    Loaded {
        env_prefix_valid: bool,
        by_path: BTreeMap<String, no_mistakes_core::codebase::lockfile::pnpm::PnpmImporter>,
    },
    ManagerLoaded(BTreeMap<String, WorkspaceImporter>),
    ManagerError(ImporterParseError),
}

impl LockfileImporterCache {
    pub(in crate::forbidden_workspace_closure) fn with_observer(
        observer: Option<Arc<no_mistakes_core::diagnostics::InvocationObserver>>,
    ) -> Self {
        Self {
            entries: DashMap::with_hasher(FxBuildHasher),
            observer,
        }
    }

    pub(super) fn get_or_compute(
        &self,
        path: &Path,
        format: JsLockfileFormat,
        compute: impl FnOnce() -> ParsedImporterResult,
    ) -> Arc<ParsedImporterResult> {
        let entry = self
            .entries
            .entry((path.to_path_buf(), format))
            .or_insert_with(|| Arc::new(OnceLock::new()));
        let cell = Arc::clone(&entry);
        drop(entry);
        cell.get_or_init(|| {
            if let Some(observer) = &self.observer {
                observer.increment(
                    "forbidden_workspace_closure.lockfile_importer_constructions",
                    1,
                );
            }
            Arc::new(compute())
        })
        .clone()
    }
}

pub(super) fn parse_importer_content(content: &str) -> ParsedImporterResult {
    let Ok(docs) = no_mistakes_core::codebase::lockfile::pnpm::load_documents(content) else {
        return Ok(ParsedImporters::Malformed);
    };
    let by_path = docs
        .importers()
        .into_iter()
        .map(|importer| (super::normalize_importer_path(&importer.path), importer))
        .collect();
    Ok(ParsedImporters::Loaded {
        env_prefix_valid: no_mistakes_core::codebase::lockfile::pnpm::validate_env_prefix(&docs)
            .is_ok(),
        by_path,
    })
}

pub(super) fn parse_manager_importer_content(
    format: JsLockfileFormat,
    content: &str,
) -> ParsedImporterResult {
    let parsed = match format {
        JsLockfileFormat::Npm => parse_npm_importers(content),
        JsLockfileFormat::Yarn => parse_yarn_importers(content),
        JsLockfileFormat::Bun => parse_bun_importers(content),
        JsLockfileFormat::Pnpm => return parse_importer_content(content),
    };
    Ok(match parsed {
        Ok(importers) => ParsedImporters::ManagerLoaded(importers),
        Err(error) => ParsedImporters::ManagerError(error),
    })
}
