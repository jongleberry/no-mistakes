use crate::codebase::dependencies::extract::{
    ExportedBinding, ExtractedImport, FunctionCall, ImportedBinding, UnknownCall,
    UnreachableCallRange,
};
use crate::codebase::ts_http_calls::HttpCall;
use crate::codebase::ts_process_spawn::{LaunchGap, SpawnEdge};
use crate::codebase::ts_resources::{ResourceCall, ResourceDiagnostic};
use crate::codebase::ts_routes::refs::{RouteHelper, RouteHelperImport, RouteHelperRef, RouteRef};
use crate::codebase::ts_symbols::FileSymbols;
#[doc(hidden)]
pub use no_mistakes_ts_analysis::ancestry;
use std::sync::{atomic::AtomicU64, Arc};
mod cache_types;
pub(crate) mod literal_sets;
pub(crate) mod sql_relations;
pub mod static_calls;
mod string_literals;
use cache_types::{
    AppSelectorOccurrencesCache, AppTextTargetsCache, PlaywrightRoutesCache,
    RouteReachableFilesCache,
};
pub(crate) use no_mistakes_ts_analysis::call_sites;
pub use sql_relations::SqlRelationTargets;
pub(crate) use string_literals::collect as collect_string_literals;
pub use string_literals::StringLiteralFact;
mod collect;
pub(crate) mod cross_module;
pub(crate) mod domain;
mod map;
mod map_iter;
mod node_require;
pub use map_iter::{TsFactMapIntoIter, TsFactMapIter, TsFactMapIterMut};
pub(crate) use no_mistakes_rules_queues::facts as queue_facts;
mod plan;
pub use plan::TsFactPlan;
pub(crate) mod react_analysis;
pub use call_sites::CallSiteFact;
pub(crate) use collect::{
    collect_file_facts_from_program, collect_file_facts_from_program_with_semantic,
    collect_ts_facts_with_context_sources_and_session,
    collect_ts_facts_with_context_sources_and_session_serializing_paths,
};
pub use collect::{
    collect_ts_facts, collect_ts_facts_with_context, collect_ts_facts_with_context_and_sources,
    collect_ts_facts_with_session_and_context,
};
pub use domain::{
    BackendRouteFact, CallOwnerFact, EffectCallFact, RscEnvironmentFact, TsFactContext,
};
#[derive(Debug, Clone, Default)]
pub struct TsFileFacts {
    pub(crate) literal_sets: Option<Arc<literal_sets::Sets>>,
    /// Call start offsets whose receiver is a provable built-in value.
    pub builtin_receiver_calls: crate::fx::FxHashSet<u32>,
    /// Exact callback positions proved by the receiver's built-in family.
    pub builtin_callback_calls: crate::fx::FxHashMap<(u32, u32), Option<&'static [usize]>>,
    pub known_nonbuiltin_receiver_calls: crate::fx::FxHashSet<(u32, u32)>,
    pub module_bindings: Option<Arc<super::module_facts::TypeScriptModuleFacts>>,
    pub module_reads: Vec<super::module_facts::ModuleRead>,
    /// A source read or collector failure. Consumers that need a complete answer
    /// must surface this instead of treating the empty facts as a successful result.
    pub operational_error: Option<String>,
    /// Parser diagnostic for this source file. Facts may contain the parser's
    /// recovered AST, but consumers that require sound syntax can reject it.
    pub parse_error: Option<String>,
    /// Whether [`Self::parse_error`] came from a parser panic rather than a
    /// recoverable diagnostic. Such partial facts must not answer sound
    /// symbol queries.
    pub fatal_parse_error: bool,
    pub source: Option<std::sync::Arc<str>>,
    pub string_literals: Option<Arc<Vec<StringLiteralFact>>>,
    pub static_calls: Option<Arc<Vec<static_calls::StaticCallFact>>>,
    pub(crate) sql_relations: Option<Arc<Vec<sql_relations::SqlRelationFact>>>,
    pub imports: Vec<ExtractedImport>,
    /// Sorted indices into imports evaluated on instance construction.
    pub instance_field_imports: Vec<usize>,
    /// Sorted offsets of callbacks passed to calls, distinct from closure ownership.
    pub callback_arguments: Vec<u32>,
    /// Sorted offsets of anonymous closures proved uncalled and non-escaping.
    pub uncalled_closures: Vec<u32>,
    pub immediate_calls: Vec<(
        Option<crate::codebase::dependencies::extract::CallableId>,
        crate::codebase::dependencies::extract::CallableId,
    )>,
    pub eager_require_specifiers: Vec<String>,
    pub imported_bindings: Vec<ImportedBinding>,
    pub exported_bindings: Vec<ExportedBinding>,
    pub value_flow: crate::codebase::dependencies::extract::ValueFlowFacts,
    pub callable_aliases: Vec<crate::codebase::dependencies::extract::CallableAlias>,
    pub star_reexport_specifiers: Vec<String>,
    pub per_item_calls: Vec<crate::codebase::dependencies::extract::PerItemCall>,
    pub table_calls: crate::codebase::dependencies::extract::PerItemTableCalls,
    pub function_calls: Vec<FunctionCall>,
    /// Sorted, disjoint dead ranges per exact callable; syntactic graph output stays unchanged.
    pub unreachable_call_ranges: Vec<UnreachableCallRange>,
    pub import_inactive_call_ranges: Vec<(u32, u32)>,
    pub unknown_calls: Vec<UnknownCall>,
    pub call_sites: Vec<CallSiteFact>,
    pub call_owners: Vec<CallOwnerFact>,
    pub resource_calls: Vec<ResourceCall>,
    pub resource_diagnostics: Vec<ResourceDiagnostic>,
    pub symbol_references: Vec<FunctionCall>,
    /// Sorted indices of type-only entries in symbol_references.
    pub erased_references: Vec<usize>,
    pub exported_functions: Vec<String>,
    pub exported_resource_roots: Vec<String>,
    pub exported_resource_scopes: Vec<String>,
    pub known_function_scopes: Vec<String>,
    pub callable_scope_ids: Vec<(crate::codebase::dependencies::extract::CallableId, String)>,
    pub callable_bindings: Vec<(
        usize,
        String,
        crate::codebase::dependencies::extract::CallableId,
    )>,
    pub callable_binding_declared_at: Vec<(usize, String, u32)>,
    pub class_member_callable_ids: Vec<(
        crate::codebase::dependencies::extract::CallableId,
        String,
        crate::codebase::dependencies::extract::CallableId,
    )>,
    pub static_getter_callable_ids: Vec<(
        crate::codebase::dependencies::extract::CallableId,
        String,
        crate::codebase::dependencies::extract::CallableId,
    )>,
    pub static_setter_callable_ids: Vec<(
        crate::codebase::dependencies::extract::CallableId,
        String,
        crate::codebase::dependencies::extract::CallableId,
    )>,
    pub lexical_scope_parents: Vec<(usize, Option<usize>)>,
    pub callable_scopes: Vec<String>,
    pub class_scopes: Vec<String>,
    /// Exact class shapes and constructor display spans from the shared AST.
    #[doc(hidden)]
    pub ancestry: ancestry::AncestryFacts,
    pub abstract_classes: Vec<crate::codebase::dependencies::extract::CallableId>,
    pub receiver_dispatch: crate::codebase::dependencies::extract::ReceiverDispatch,
    pub private_instance_methods: Vec<crate::codebase::dependencies::extract::CallableId>,
    pub initialized_fields: Vec<(crate::codebase::dependencies::extract::CallableId, String)>,
    pub instance_members: Vec<(
        crate::codebase::dependencies::extract::CallableId,
        (
            crate::codebase::dependencies::extract::CallableId,
            crate::codebase::dependencies::extract::InvocationKind,
        ),
    )>,
    pub private_constructor_classes: Vec<crate::codebase::dependencies::extract::CallableId>,
    /// One-based declaration line of each class with a static or dynamic base.
    pub class_declaration_lines: Vec<(crate::codebase::dependencies::extract::CallableId, u32)>,
    /// Namespace declarations, the uses of their names, and ambient classes.
    pub namespaces: crate::codebase::dependencies::extract::NamespaceFacts,
    pub has_unknown_top_level_call: bool,
    pub is_pure_reexport_module: bool,
    pub(crate) inert_module_body: bool,
    pub symbols: Option<Arc<FileSymbols>>,
    pub(crate) cross_module: Option<Arc<cross_module::FileFacts>>,
    pub route_refs: Vec<RouteRef>,
    pub route_helpers: Vec<RouteHelper>,
    pub route_helper_imports: Vec<RouteHelperImport>,
    pub route_helper_refs: Vec<RouteHelperRef>,
    pub backend_routes: Vec<BackendRouteFact>,
    pub queue_usage: Option<queue_facts::usage::QueueUsage>,
    pub queue_definitions: Vec<crate::codebase::ts_queues::factory::QueueDefinition>,
    pub(crate) queue_project: Option<queue_facts::FileFacts>,
    pub http_calls: Vec<HttpCall>,
    pub(crate) project_http_calls: Vec<domain::ProjectHttpCall>,
    pub process_spawns: Vec<SpawnEdge>,
    pub(crate) process_spawn_gaps: Vec<LaunchGap>,
    pub(crate) server_routes: Option<react_analysis::server::FileFacts>,
    pub react_components: Arc<Vec<react_analysis::component::ComponentFacts>>,
    pub effect_calls: Vec<EffectCallFact>,
    pub rsc_environment: Option<RscEnvironmentFact>,
    pub trpc_procedures: crate::codebase::ts_trpc::router::RouterModule,
    pub trpc_calls: Vec<crate::codebase::ts_trpc::TrpcCallFact>,
    pub playwright_navigation: Option<Arc<no_mistakes_playwright::navigation::FileNavigation>>,
}

include!("facts/slots.rs");

#[derive(Clone)]
pub struct TsFactMap {
    pub(crate) integration_route_links:
        crate::codebase::playwright_facts::integration::PreparedLinks,
    facts: crate::codebase::ts_source::FileIdMap<TsFactSlot>,
    plan: TsFactPlan,
    /// Unique generations keep independently mutated clones from sharing stale cache entries.
    playwright_scan_epoch: Arc<AtomicU64>,
    /// Copied on `Clone` so an unmutated clone keeps the previous universe.
    pub(crate) playwright_scan_generation: u64,
    pub(crate) app_selector_occurrences_cache: AppSelectorOccurrencesCache,
    pub(crate) playwright_routes_cache: PlaywrightRoutesCache,
    pub(crate) app_text_targets_cache: AppTextTargetsCache,
    pub(crate) route_reachable_files_cache: RouteReachableFilesCache,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod domain_visible_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
