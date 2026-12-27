use super::options::Targets;
use crate::call_graph::CallSiteView;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_ts_facts::extract::{
    CallableId, ExportedBinding, FunctionCall, ImportedBinding, ValueFlowFacts,
};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// Borrowed TypeScript facts for a clean (error-free) file.
#[derive(Clone, Copy)]
pub struct TransactionFileFacts<'a> {
    pub value_flow: &'a ValueFlowFacts,
    pub imported_bindings: &'a [ImportedBinding],
    pub exported_bindings: &'a [ExportedBinding],
    pub star_reexport_specifiers: &'a [String],
    pub callable_bindings: &'a [(usize, String, CallableId)],
    pub callable_binding_declared_at: &'a [(usize, String, u32)],
    pub callable_scope_ids: &'a [(CallableId, String)],
    pub exported_functions: &'a [String],
    pub class_scopes: &'a [String],
    pub builtin_receiver_calls: &'a FxHashSet<u32>,
    pub builtin_callback_calls: &'a FxHashMap<(u32, u32), Option<&'static [usize]>>,
    pub symbol_references: &'a [FunctionCall],
}

/// Prepared rule application inputs passed to [`super::check`].
pub struct TransactionApplication<'a> {
    pub message_prefix: Option<&'a str>,
    pub policy: Unanalyzable,
    pub targets: Targets<'a>,
    pub files: Vec<PathBuf>,
}

/// A configured name need not appear as a source import in the graph.
pub enum ConfiguredModule {
    File(PathBuf),
    External,
    Unknown,
}

/// Call-graph and file-facts host interface for `queue-no-enqueue-in-transaction`.
pub trait TransactionRuleHost: Sync {
    type Site: CallSiteView;

    fn configured_module(&self, _from: &Path, _specifier: &str) -> ConfiguredModule {
        ConfiguredModule::Unknown
    }

    fn call_sites_in_file(&self, file: &Path) -> &[Self::Site];
    fn clean_file_facts(&self, file: &Path) -> Option<TransactionFileFacts<'_>>;
    fn resolve_import_file(&self, from: &Path, specifier: &str) -> Option<&Path>;
}
