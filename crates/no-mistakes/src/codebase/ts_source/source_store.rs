use super::{FileId, FileInventory};
use crate::codebase::lang_frontends::source_text::SourceLanguage;
use dashmap::{DashMap, DashSet};
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicUsize, Arc, OnceLock};
mod config_locations;
mod disable_comments;
mod discovery_facts;
mod discovery_scan;
#[doc(hidden)]
pub use disable_comments::SourceDisableComments;
mod dockerfile;
mod file_reads;
mod json;
pub use json::{JsonLoadError, JsonParseOutcome};
mod go;
mod graphql;
mod msbuild;
pub(crate) use msbuild::MsbuildError;
mod optional;
pub(crate) use optional::is_csharp_path;
mod playwright_navigation;
mod ports;
mod positional_yaml;
mod python;
pub(crate) use python::parse_python;
mod policy;
mod read;
mod regular_paths;
mod roots;
mod rust_complexity;
mod rust_parses;
mod samples;
mod sass;
mod structured_yaml;
mod validation;
mod yaml;
/// Memoized result of a strict UTF-8 source read.
pub use no_mistakes_ts_analysis::source_access::SourceReadOutcome;
use read::once_lock_slot;
pub(crate) use read::resolve_path_preserving_symlinks;
use validation::ValidatedPathCache;
pub(crate) use yaml::yaml_error_line;
type JsonParseSlots = DashMap<PathBuf, Arc<OnceLock<JsonParseOutcome>>>;
type YamlDocumentSlots = DashMap<(PathBuf, yaml::YamlProjection), Arc<OnceLock<yaml::CachedYaml>>>;
/// Request-local inventory retaining successful reads and failures until drop.
#[doc(hidden)]
pub struct SourceStore {
    sass: OnceLock<sass::Slots>,
    graphql: OnceLock<graphql::Slots>,
    samples: OnceLock<samples::Samples>,
    physical: Option<Arc<SourceStore>>,
    skipped: Arc<OnceLock<DashMap<PathBuf, String>>>,
    policy: Arc<OnceLock<policy::ReadPolicy>>,
    python_diagnostics: python::Diagnostics,
    pub(crate) auto_imports: OnceLock<super::auto_imports::Catalog>,
    #[doc(hidden)]
    pub plan_links: OnceLock<Arc<crate::codebase::dependencies::graph::LinkedInputs>>,
    linked_visible_aliases:
        OnceLock<Vec<no_mistakes_ts_analysis::source_access::LinkedDirectoryAlias>>,
    linked_alias_index_builds: AtomicUsize,
    linked_alias_resolutions: AtomicUsize,
    pub(crate) query_links: OnceLock<Arc<crate::codebase::dependencies::graph::LinkedInputs>>,
    pub(crate) ruby_mixin_gaps: OnceLock<Vec<(PathBuf, u32)>>,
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
    php_discovery_facts: OnceLock<discovery_facts::PhpSlots>,
    jvm_discovery_symbols: OnceLock<discovery_facts::JvmSlots>,
    native_dynamo: OnceLock<go::NativeDynamoSlots>,
    rust_complexity: OnceLock<rust_complexity::Slots>,
    task_configs: OnceLock<json::TaskConfigSlots>,
    json_parses: JsonParseSlots,
    yaml_documents: OnceLock<YamlDocumentSlots>,
    positional_yaml: OnceLock<positional_yaml::Slots>,
    dockerfiles: OnceLock<dockerfile::Cache>,
    structured_yaml: OnceLock<structured_yaml::StructuredYamlSlots>,
    config_locations: config_locations::LocationCache,
    supplemental_reads: DashMap<PathBuf, Arc<OnceLock<SourceReadOutcome>>>,
    source_projections: DashMap<PathBuf, Arc<OnceLock<SourceReadOutcome>>>,
    any_encoding_projections: OnceLock<optional::AnyEncodingSlots>,
    disable_comments: OnceLock<disable_comments::DisableCommentSlots>,
    validated_regular_paths: ValidatedPathCache,
    workflow_paths: validation::WorkflowPathCache,
    guarded_workflows: DashSet<PathBuf>,
    trusted_regular_paths: DashSet<PathBuf>,
    physical_reads: AtomicUsize,
    pub(crate) cargo_docs:
        OnceLock<crate::codebase::dependencies::graph::rust_test_facts::doctests::Documents>,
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
            sass: OnceLock::new(),
            graphql: OnceLock::new(),
            samples: OnceLock::new(),
            physical: None,
            skipped: Arc::default(),
            policy: Arc::default(),
            reads: (0..inventory.len()).map(|_| OnceLock::new()).collect(),
            inventory,
            python_diagnostics: Default::default(),
            auto_imports: OnceLock::new(),
            plan_links: OnceLock::new(),
            linked_visible_aliases: OnceLock::new(),
            linked_alias_index_builds: AtomicUsize::new(0),
            linked_alias_resolutions: AtomicUsize::new(0),
            query_links: OnceLock::new(),
            ruby_mixin_gaps: Default::default(),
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
            php_discovery_facts: OnceLock::new(),
            jvm_discovery_symbols: OnceLock::new(),
            native_dynamo: OnceLock::new(),
            rust_complexity: OnceLock::new(),
            task_configs: OnceLock::new(),
            json_parses: DashMap::new(),
            yaml_documents: OnceLock::new(),
            positional_yaml: OnceLock::new(),
            dockerfiles: OnceLock::new(),
            structured_yaml: OnceLock::new(),
            config_locations: OnceLock::new(),
            supplemental_reads: DashMap::new(),
            source_projections: DashMap::new(),
            any_encoding_projections: OnceLock::new(),
            disable_comments: OnceLock::new(),
            validated_regular_paths: DashMap::new(),
            workflow_paths: validation::WorkflowPathCache::default(),
            guarded_workflows: DashSet::new(),
            trusted_regular_paths: DashSet::new(),
            physical_reads: AtomicUsize::new(0),
            cargo_docs: Default::default(),
            rust_parses: Default::default(),
            json_parse_count: AtomicUsize::new(0),
            yaml_parse_count: AtomicUsize::new(0),
        }
    }
    #[doc(hidden)]
    pub fn ruby_mixin_gaps(&self) -> &[(PathBuf, u32)] {
        self.ruby_mixin_gaps
            .get()
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    pub(crate) fn with_complete_inventory(mut self) -> Self {
        self.complete_inventory = true;
        self
    }
    pub fn inventory_is_complete(&self) -> bool {
        self.complete_inventory
    }
    #[doc(hidden)]
    pub fn inventory(&self) -> &Arc<FileInventory> {
        &self.inventory
    }
    #[doc(hidden)]
    pub fn observer(&self) -> Option<&Arc<crate::diagnostics::InvocationObserver>> {
        self.observer.as_ref()
    }
}
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
