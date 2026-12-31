use crate::codebase::dependencies::extract::{
    CallableAlias, CallableId, ExportedBinding, ExtractedImport, FunctionCall, ImportedBinding,
    InvocationKind, NamespaceFacts, PerItemCall, PerItemTableCalls, ReceiverDispatch, UnknownCall,
    UnreachableCallRange, ValueFlowFacts,
};
use crate::codebase::ts_http_calls::HttpCall;
use crate::codebase::ts_process_spawn::{LaunchGap, PendingShell, SpawnEdge};
use crate::codebase::ts_resources::{ResourceCall, ResourceDiagnostic};
use crate::codebase::ts_routes::refs::{
    PlaywrightRouteFacts, RouteHelper, RouteHelperImport, RouteHelperRef, RouteRef,
};
use crate::codebase::ts_symbols::FileSymbols;
use crate::fx::{FxHashMap, FxHashSet};
#[doc(hidden)]
pub use no_mistakes_ts_analysis::ancestry;
use std::sync::{atomic::AtomicU64, Arc};
mod cache_types;
mod call_demand;
mod call_demand_injected;
mod demand_vec;
mod import_erasure;
pub use call_demand::VitestReceiverRef;
pub(crate) use call_demand::{
    classify_vitest_receiver_ref, ImportReachability, VitestImportReceiver,
};
pub use demand_vec::DemandVec;
#[doc(hidden)]
pub mod literal_sets;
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
pub(crate) mod collect;
pub mod cross_module;
pub(crate) mod domain;
mod map;
mod map_iter;
mod node_require;
pub use map_iter::{TsFactMapIntoIter, TsFactMapIter, TsFactMapIterMut};
pub(crate) use no_mistakes_queue_engine::facts as queue_facts;
mod plan;
pub use plan::TsFactPlan;
#[doc(hidden)]
pub mod react_analysis;
pub use call_sites::CallSiteFact;
pub(crate) use collect::{
    collect_file_facts_from_program, collect_file_facts_from_program_with_semantic,
};
pub use collect::{
    collect_ts_facts, collect_ts_facts_with_context, collect_ts_facts_with_context_and_sources,
    collect_ts_facts_with_context_sources_and_session,
    collect_ts_facts_with_context_sources_and_session_serializing_paths,
    collect_ts_facts_with_session_and_context,
};
pub use domain::{
    BackendRouteFact, CallOwnerFact, EffectCallFact, RscEnvironmentFact, TsFactContext,
};
#[derive(Debug, Clone, Default)]
pub struct TsFileFacts {
    /// Type imports, symbol uses, and unreadable gaps collected from JavaScript JSDoc.
    pub(crate) jsdoc: collect::JsdocFacts,
    #[doc(hidden)]
    pub literal_sets: Option<Arc<literal_sets::Sets>>,
    /// Call start offsets whose receiver is a provable built-in value.
    pub builtin_receiver_calls: FxHashSet<u32>,
    /// Exact callback positions proved by the receiver's built-in family.
    pub builtin_callback_calls: FxHashMap<(u32, u32), Option<&'static [usize]>>,
    pub known_nonbuiltin_receiver_calls: FxHashSet<(u32, u32)>,
    pub module_bindings: Option<Arc<super::module_facts::TypeScriptModuleFacts>>,
    pub module_reads: Vec<super::module_facts::ModuleRead>,
    /// A source read or collector failure. Consumers that need a complete answer
    /// must surface this instead of treating the empty facts as a successful result.
    pub operational_error: Option<String>,
    /// Parser diagnostic for this source file. Facts may contain the parser's
    /// recovered AST, but consumers that require sound syntax can reject it.
    pub parse_error: Option<String>,
    /// A parser panic prevents sound symbol queries even with recovered facts.
    pub fatal_parse_error: bool,
    pub source: Option<std::sync::Arc<str>>,
    pub string_literals: Option<Arc<Vec<StringLiteralFact>>>,
    pub erased_imports: no_mistakes_ts_facts::erased_imports::Candidates,
    pub static_calls: Option<Arc<Vec<static_calls::StaticCallFact>>>,
    pub(crate) sql_relations: Option<Arc<Vec<sql_relations::SqlRelationFact>>>,
    pub(crate) angular_resources: Vec<String>,
    pub(crate) component_scripts: Vec<String>,
    pub(crate) component_resource_gap: Option<String>,
    pub imports: Vec<ExtractedImport>,
    /// Sorted indices into imports evaluated on instance construction.
    pub instance_field_imports: Vec<usize>,
    /// Sorted offsets of callbacks passed to calls, distinct from closure ownership.
    pub callback_arguments: Vec<u32>,
    /// Sorted offsets of anonymous closures proved uncalled and non-escaping.
    pub uncalled_closures: Vec<u32>,
    pub immediate_calls: Vec<(Option<CallableId>, CallableId)>,
    pub eager_require_specifiers: Vec<String>,
    pub imported_bindings: Vec<ImportedBinding>,
    pub exported_bindings: Vec<ExportedBinding>,
    pub value_flow: ValueFlowFacts,
    pub callable_aliases: Vec<CallableAlias>,
    pub star_reexport_specifiers: Vec<String>,
    pub per_item_calls: Vec<PerItemCall>,
    pub table_calls: PerItemTableCalls,
    pub function_calls: DemandVec<FunctionCall>,
    pub(crate) call_demand: call_demand::CallDemandState,
    /// Sorted, disjoint dead ranges per exact callable; syntactic graph output stays unchanged.
    pub unreachable_call_ranges: Vec<UnreachableCallRange>,
    pub import_inactive_call_ranges: Vec<(u32, u32)>,
    pub unknown_calls: Vec<UnknownCall>,
    pub call_sites: Vec<CallSiteFact>,
    pub call_owners: Vec<CallOwnerFact>,
    pub manual_mock_specifiers: Vec<no_mistakes_ts_facts::module_facts::ManualMock>,
    pub manual_forwards: Vec<no_mistakes_ts_facts::module_facts::ManualForward>,
    pub resource_calls: Vec<ResourceCall>,
    pub resource_diagnostics: Vec<ResourceDiagnostic>,
    pub symbol_references: DemandVec<FunctionCall>,
    /// Sorted indices of type-only entries in symbol_references.
    pub erased_references: Vec<usize>,
    pub exported_functions: Vec<String>,
    pub exported_resource_roots: Vec<String>,
    pub exported_resource_scopes: Vec<String>,
    pub known_function_scopes: Vec<String>,
    pub callable_scope_ids: Vec<(CallableId, String)>,
    pub callable_bindings: Vec<(usize, String, CallableId)>,
    pub callable_binding_declared_at: Vec<(usize, String, u32)>,
    pub class_member_callable_ids: Vec<(CallableId, String, CallableId)>,
    pub static_getter_callable_ids: Vec<(CallableId, String, CallableId)>,
    pub static_setter_callable_ids: Vec<(CallableId, String, CallableId)>,
    pub lexical_scope_parents: Vec<(usize, Option<usize>)>,
    pub callable_scopes: Vec<String>,
    pub class_scopes: Vec<String>,
    /// Exact class shapes and constructor display spans from the shared AST.
    #[doc(hidden)]
    pub ancestry: ancestry::AncestryFacts,
    pub abstract_classes: Vec<CallableId>,
    pub receiver_dispatch: ReceiverDispatch,
    pub private_instance_methods: Vec<CallableId>,
    pub initialized_fields: Vec<(CallableId, String)>,
    pub instance_members: Vec<(CallableId, (CallableId, InvocationKind))>,
    pub private_constructor_classes: Vec<CallableId>,
    /// One-based declaration line of each class with a static or dynamic base.
    pub class_declaration_lines: Vec<(CallableId, u32)>,
    /// Namespace declarations, the uses of their names, and ambient classes.
    pub namespaces: NamespaceFacts,
    pub has_unknown_top_level_call: bool,
    pub is_pure_reexport_module: bool,
    pub(crate) inert_module_body: bool,
    pub(crate) has_goto_member: bool,
    pub symbols: Option<Arc<FileSymbols>>,
    pub cross_module: Option<Arc<cross_module::FileFacts>>,
    pub route_refs: Vec<RouteRef>,
    pub playwright_routes: PlaywrightRouteFacts,
    pub route_helpers: Vec<RouteHelper>,
    pub route_helper_imports: Vec<RouteHelperImport>,
    pub route_helper_refs: Vec<RouteHelperRef>,
    pub backend_routes: Vec<BackendRouteFact>,
    pub queue_usage: Option<queue_facts::usage::QueueUsage>,
    pub queue_definitions: Vec<crate::codebase::ts_queues::factory::QueueDefinition>,
    pub(crate) queue_project: Option<queue_facts::FileFacts>,
    pub(crate) kafka_ts: Option<crate::codebase::lang_frontends::KafkaTsFacts>,
    pub http_calls: Vec<HttpCall>,
    pub(crate) project_http_calls: Vec<domain::ProjectHttpCall>,
    pub(crate) pending_shells: Vec<PendingShell>,
    pub process_spawns: Vec<SpawnEdge>,
    pub(crate) process_spawn_gaps: Vec<LaunchGap>,
    pub(crate) server_routes: Option<Box<react_analysis::server::FileFacts>>,
    pub react_components: Arc<Vec<react_analysis::component::ComponentFacts>>,
    pub effect_calls: Vec<EffectCallFact>,
    pub rsc_environment: Option<RscEnvironmentFact>,
    pub trpc_procedures: crate::codebase::ts_trpc::router::RouterModule,
    pub trpc_calls: Vec<crate::codebase::ts_trpc::TrpcCallFact>,
    pub playwright_navigation: Option<Arc<no_mistakes_playwright::navigation::FileNavigation>>,
    pub(crate) next_mount: no_mistakes_playwright::analysis::context::AppMount,
    pub next_mappings:
        Option<Box<no_mistakes_playwright::nextjs_redirect_destinations::mappings::Mappings>>,
}
include!("facts/slots.rs");
impl TsFileFacts {
    pub fn cached_dynamic_import_reachers(&self) -> Option<&std::collections::HashSet<CallableId>> {
        let reachability = self.call_demand.import_reachability.as_ref()?;
        Some(&reachability.dynamic_import_reachers)
    }
}
#[derive(Clone)]
pub struct TsFactMap {
    pub integration_route_links: crate::codebase::playwright_facts::integration::PreparedLinks,
    facts: crate::codebase::ts_source::FileIdMap<TsFactSlot>,
    plan: TsFactPlan,
    /// Unique generations keep independently mutated clones from sharing stale cache entries.
    playwright_scan_epoch: Arc<AtomicU64>,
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
