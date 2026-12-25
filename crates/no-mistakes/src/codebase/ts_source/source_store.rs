use super::{FileId, FileInventory};
use crate::codebase::lang_frontends::source_text::SourceLanguage;
use dashmap::{DashMap, DashSet};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicUsize, Arc, OnceLock};
mod config_locations;
mod disable_comments;
pub(crate) use disable_comments::SourceDisableComments;
mod dockerfile;
mod duplication;
mod json;
pub use json::{JsonLoadError, JsonParseOutcome};
mod go;
mod msbuild;
pub(crate) use msbuild::MsbuildError;
mod optional;
mod playwright_navigation;
mod ports;
mod positional_yaml;
mod python;
mod read;
mod regular_paths;
mod roots;
mod rust_complexity;
mod rust_parses;
mod structured_yaml;
mod validation;
mod yaml;
/// Memoized result of a strict UTF-8 source read.
pub use no_mistakes_ts_analysis::source_access::SourceReadOutcome;
use read::once_lock_slot;
pub(crate) use read::resolve_path_preserving_symlinks;
use validation::ValidatedPathCache;
type JsonParseSlots = DashMap<PathBuf, Arc<OnceLock<JsonParseOutcome>>>;
type YamlDocumentSlots = DashMap<(PathBuf, yaml::YamlProjection), Arc<OnceLock<yaml::CachedYaml>>>;
/// Request-local inventory retaining successful reads and failures until drop.
#[doc(hidden)]
pub struct SourceStore {
    pub(crate) python_errors: OnceLock<DashMap<PathBuf, String>>,
    pub(crate) unread_sources: OnceLock<DashMap<(PathBuf, SourceLanguage), String>>,
    inventory: Arc<FileInventory>,
    complete_inventory: bool,
    inferred_roots: roots::InferredRootSlots,
    observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    reads: Vec<OnceLock<SourceReadOutcome>>,
    pub(crate) rust_scans:
        OnceLock<crate::codebase::rules::test_no_live_repository_scan::rust::RustScans>,
    rust_test_skips: OnceLock<rust_parses::TestSkipSlots>,
    msbuild: OnceLock<msbuild::Slots>,
    playwright_navigations: OnceLock<playwright_navigation::Slots>,
    ports: OnceLock<ports::Slots>,
    go: OnceLock<go::Slots>,
    python: OnceLock<python::Slots>,
    queue: OnceLock<go::Slots>,
    native_dynamo: OnceLock<go::DynamoSlots>,
    rust_complexity: OnceLock<rust_complexity::Slots>,
    duplication_tokens: OnceLock<duplication::Slots>,
    task_configs: OnceLock<json::TaskConfigSlots>,
    json_parses: JsonParseSlots,
    yaml_documents: OnceLock<YamlDocumentSlots>,
    positional_yaml: OnceLock<positional_yaml::Slots>,
    dockerfiles: OnceLock<dockerfile::Cache>,
    structured_yaml: OnceLock<structured_yaml::StructuredYamlSlots>,
    config_locations: config_locations::LocationCache,
    supplemental_reads: DashMap<PathBuf, Arc<OnceLock<SourceReadOutcome>>>,
    source_projections: DashMap<PathBuf, Arc<OnceLock<SourceReadOutcome>>>,
    disable_comments: OnceLock<disable_comments::DisableCommentSlots>,
    validated_regular_paths: ValidatedPathCache,
    workflow_paths: validation::WorkflowPathCache,
    guarded_workflows: DashSet<PathBuf>,
    trusted_regular_paths: DashSet<PathBuf>,
    physical_reads: AtomicUsize,
    rust_parses: rust_parses::RustParses,
    json_parse_count: AtomicUsize,
    yaml_parse_count: AtomicUsize,
}
impl SourceStore {
    #[doc(hidden)]
    pub fn new(inventory: Arc<FileInventory>) -> Self {
        Self::new_observed(inventory, None)
    }
    #[doc(hidden)]
    pub fn new_observed(
        inventory: Arc<FileInventory>,
        observer: Option<Arc<crate::diagnostics::InvocationObserver>>,
    ) -> Self {
        Self {
            reads: (0..inventory.len()).map(|_| OnceLock::new()).collect(),
            inventory,
            python_errors: OnceLock::new(),
            unread_sources: OnceLock::new(),
            complete_inventory: false,
            inferred_roots: OnceLock::new(),
            observer,
            rust_scans: OnceLock::new(),
            rust_test_skips: OnceLock::new(),
            msbuild: OnceLock::new(),
            playwright_navigations: OnceLock::new(),
            ports: OnceLock::new(),
            go: OnceLock::new(),
            python: OnceLock::new(),
            queue: OnceLock::new(),
            native_dynamo: OnceLock::new(),
            rust_complexity: OnceLock::new(),
            duplication_tokens: OnceLock::new(),
            task_configs: OnceLock::new(),
            json_parses: DashMap::new(),
            yaml_documents: OnceLock::new(),
            positional_yaml: OnceLock::new(),
            dockerfiles: OnceLock::new(),
            structured_yaml: OnceLock::new(),
            config_locations: OnceLock::new(),
            supplemental_reads: DashMap::new(),
            source_projections: DashMap::new(),
            disable_comments: OnceLock::new(),
            validated_regular_paths: DashMap::new(),
            workflow_paths: validation::WorkflowPathCache::default(),
            guarded_workflows: DashSet::new(),
            trusted_regular_paths: DashSet::new(),
            physical_reads: AtomicUsize::new(0),
            rust_parses: Default::default(),
            json_parse_count: AtomicUsize::new(0),
            yaml_parse_count: AtomicUsize::new(0),
        }
    }
    pub(crate) fn with_complete_inventory(mut self) -> Self {
        self.complete_inventory = true;
        self
    }
    pub(crate) fn inventory_is_complete(&self) -> bool {
        self.complete_inventory
    }
    #[doc(hidden)]
    pub fn inventory(&self) -> &Arc<FileInventory> {
        &self.inventory
    }
    pub(crate) fn observer(&self) -> Option<&Arc<crate::diagnostics::InvocationObserver>> {
        self.observer.as_ref()
    }
    #[doc(hidden)]
    pub fn read(&self, id: FileId) -> Option<SourceReadOutcome> {
        let path = self.inventory.path(id)?;
        let slot = self.reads.get(id.index())?;
        self.increment("source.requests", 1);
        let physical_read = Cell::new(false);
        let result = slot
            .get_or_init(|| {
                physical_read.set(true);
                self.record_source_read(path);
                match self.read_utf8_observed(path) {
                    Ok(source) => {
                        self.increment("source.bytes", source.len() as u64);
                        Ok(source)
                    }
                    Err(error) => {
                        self.increment("source.read_errors", 1);
                        Err(Arc::new(error))
                    }
                }
            })
            .clone();
        if !physical_read.get() {
            self.increment("source.cache_hits", 1);
        }
        Some(result)
    }
    #[doc(hidden)]
    pub fn read_path(&self, path: &Path) -> SourceReadOutcome {
        if let Some(id) = self.inventory.id_for_normalized_path(path) {
            return self.read(id).expect("inventory IDs resolve");
        }
        let path = resolve_path_preserving_symlinks(path);
        if let Some(id) = self.inventory.id_for_normalized_path(&path) {
            return self.read(id).expect("inventory IDs resolve");
        }
        let cell = once_lock_slot(&self.supplemental_reads, path.clone());
        self.increment("source.requests", 1);
        let physical_read = Cell::new(false);
        let result = cell
            .get_or_init(|| {
                physical_read.set(true);
                self.record_source_read(&path);
                match self.read_utf8_observed(&path) {
                    Ok(source) => {
                        self.increment("source.bytes", source.len() as u64);
                        Ok(source)
                    }
                    Err(error) => {
                        self.increment("source.read_errors", 1);
                        Err(Arc::new(error))
                    }
                }
            })
            .clone();
        if !physical_read.get() {
            self.increment("source.cache_hits", 1);
        }
        result
    }
}
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
