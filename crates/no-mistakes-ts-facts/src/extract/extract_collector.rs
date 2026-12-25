#[derive(Clone, Copy, Default)]
struct DecoratorApplications {
    member: bool,
    any: bool,
    static_started: bool,
}
struct AggregateAliasCandidate {
    binding_scope: usize,
    lexical_scope_depth: usize,
    local: String,
    target: String,
    declared_at: u32,
    owner: Option<String>,
    owner_id: Option<CallableId>,
}
#[derive(Default)]
struct ImportCollector {
    transparent_receiver_writes: std::sync::Arc<FxHashSet<u32>>,
    #[cfg(all(test, feature = "test-instrumentation"))]
    statement_mode: statement_mode::Mode,
    bare_callable_callee: Option<u32>,
    assignment_member: Option<AssignmentMember>,
    /// Zero-based line starts, omitted when no consumer needs line numbers.
    line_starts: Vec<u32>,
    imports: Vec<ExtractedImport>,
    instance_field_imports: Vec<usize>,
    callback_arguments: Vec<u32>,
    uncalled_closures: Vec<u32>,
    immediate_calls: Vec<(Option<CallableId>, CallableId)>,
    eager_require_specifiers: std::collections::BTreeSet<String>,
    conditional_execution: bool,
    receiver_replacement_is_fresh: bool,
    receiver_write_is_conditional: bool,
    receiver_write_conditional_depth: usize,
    fresh_receiver_effects: extract_value_flow::fresh_receiver_effects::FreshReceiverEffects,
    decorator_applications: DecoratorApplications,
    /// Live straight-line guarded segment and its one admitted assignment.
    receiver_conditional_region: Option<(std::num::NonZeroU32, u32)>,
    repeat_depth: usize,
    /// Repetition inherited from callable creation does not execute its body.
    call_repeat_base: usize,
    deferred_field_owner: Option<Option<CallableId>>,
    /// Synthetic ownership of a default value evaluated by the module itself.
    module_evaluation_owner: Option<CallableId>,
    sloppy_script: bool,
    /// Annex B initializes before iteration but binds only when a key exists.
    annex_b_for_in_initializer: Option<(oxc_span::Span, bool, bool, usize)>,
    function_calls: Vec<FunctionCall>,
    collect_call_eligibility: bool,
    unreachable_call_ranges: Vec<UnreachableCallRange>,
    import_inactive_call_ranges: Vec<(u32, u32)>,
    value_flow: ValueFlowFacts,
    finite_guard_calls: FxHashMap<u32, extract_value_flow::closed_identifiers::GuardCall>,
    branch_guards: extract_value_flow::closed_identifiers::BranchGuards,
    /// (guard index, scope) of each guard whose subject has no binding yet.
    unresolved_guard_scopes: Vec<(usize, usize)>,
    metadata_registry_names: FxHashSet<String>,
    metadata_lookup_calls: FxHashSet<u32>,
    metadata_rows: extract_value_flow::closed_identifiers::rows::State,
    callable_assignment_state: Option<Box<CallableAssignmentState>>,
    /// Cutoff for the current callable's body when its suffix is unreachable.
    /// Saved and restored around body traversal; absent for ordinary bodies.
    unreachable_value_binding_after: Option<u32>,
    value_binding_indexes: FxHashMap<usize, FxHashMap<String, Vec<usize>>>,
    identifier_initializers: FxHashMap<
        usize,
        FxHashMap<String, extract_value_flow::closed_identifiers::IdentifierInitializer>,
    >,
    parameter_call_origins:
        Option<std::sync::Arc<extract_value_flow::parameter_call_origins::ParameterCallOrigins>>,
    receiver_escapes: extract_value_flow::receiver_escapes::Side,
    parameter_default_origins: Option<extract_value_flow::DefaultOriginIndex>,
    value_reference_links: Option<extract_value_flow::ReferenceLinks>,
    receiver_only_bindings: Option<Box<extract_value_flow::ReceiverBindingOrigins>>,
    foreign_receiver_writes: Option<Box<extract_value_flow::ForeignReceiverWrites>>,
    active_module_provider: Option<std::sync::Arc<extract_value_flow::ModuleProviderTarget>>,
    prior_member_mutations: extract_value_flow::PriorMemberMutations,
    destructuring_phase_owner: Option<Option<CallableId>>,
    assignment_rhs_frame: Option<Box<extract_value_flow::assignment_rhs_frame::AssignmentRhsFrame>>,
    deferred_mutable_writes: Option<Box<extract_value_flow::mutable_deferred::DeferredMutations>>,
    forward_receiver_writes:
        Option<Box<extract_value_flow::forward_receiver_writes::ForwardWrites>>,
    receiver_root_phases: Option<Box<extract_value_flow::root_phase_capture::RootPhaseCapture>>,
    destructuring_phase_receipts: Option<extract_value_flow::phase_receipts::PhaseReceipts>,
    /// Present only while the normal visitor records this exact assignment leaf.
    assignment_target_start: Option<u32>,
    value_parameter_indexes: FxHashMap<usize, FxHashMap<String, Vec<usize>>>,
    opaque_text_parameter_defaults: FxHashSet<usize>,
    text_origins: extract_value_flow::TextOrigins,
    collect_value_flow: bool,
    collect_identifier_provenance: bool,
    collect_per_item_calls: bool,
    collect_query_chunk_proofs: bool,
    per_item_calls: Vec<PerItemCall>,
    table_calls: TableCallState,
    bounded_domains: BoundedDomains,
    keyset_page_calls: FxHashMap<u32, BoundedGuard>,
    bounded_batch_calls: FxHashMap<u32, Vec<(usize, String)>>,
    capped_cursor_calls: FxHashSet<u32>,
    mutable_cursor_bindings: FxHashMap<usize, FxHashSet<String>>,
    per_item_ranges: FxHashMap<Option<CallableId>, Vec<PerItemRange>>,
    unknown_calls: Vec<UnknownCall>,
    collect_symbol_references: bool,
    symbol_references: Vec<FunctionCall>,
    function_stack: Vec<String>,
    function_id_stack: Vec<(CallableId, bool)>,
    replacement_region: Option<ReplacementRegion>,
    replacement_root_unsafe: bool,
    replacement_statement_call: Option<(u32, u32)>,
    callable_scope_ids: FxHashSet<(CallableId, String)>,
    /// Static class members have a display scope derived from the class name,
    /// which is not unique across sibling lexical scopes. Preserve their
    /// parser-owned identity next to their owning class binding.
    class_member_callable_ids: FxHashMap<CallableId, FxHashMap<String, CallableId>>,
    /// Exact method identities for reassignment checks, including instance methods.
    aggregate_callable_member_ids: FxHashMap<CallableId, FxHashMap<String, CallableId>>,
    /// `const facade = api` candidates are expanded after traversal, once the
    /// source aggregate's members have been collected.
    aggregate_alias_candidates: Vec<AggregateAliasCandidate>,
    /// `const inner = later` candidates whose target is not yet proven callable
    /// during the walk. Materialized after enclosing bindings exist.
    deferred_simple_aliases: Vec<AggregateAliasCandidate>,
    callable_binding_declared_at: Vec<FxHashMap<String, u32>>,
    lexical_binding_names: Vec<FxHashSet<String>>,
    static_getter_member_ids: FxHashMap<CallableId, FxHashMap<String, CallableId>>,
    object_getter_member_ids: FxHashMap<CallableId, FxHashSet<String>>,
    object_setter_member_ids: FxHashMap<CallableId, FxHashSet<String>>,
    static_setter_member_ids: FxHashMap<CallableId, FxHashMap<String, CallableId>>,
    class_local_bases: FxHashMap<CallableId, String>,
    abstract_classes: Vec<CallableId>,
    receiver_dispatch: ReceiverDispatch,
    private_instance_methods: Vec<CallableId>,
    instance_members: Vec<(CallableId, (CallableId, InvocationKind))>,
    initialized_fields: Vec<(CallableId, String)>,
    private_constructor_classes: Vec<CallableId>,
    class_declaration_lines: Vec<(CallableId, u32)>,
    erased_references: Vec<usize>,
    /// The object of the member expression whose reference was recorded last.
    reference_object: Option<oxc_span::Span>,
    namespace: NamespaceState,
    /// Depth of TypeScript module blocks (`namespace`, `declare module`,
    /// `declare global`) the visitor is inside. Balanced around every block.
    module_block_depth: usize,
    syntactic_caller_stack: Vec<String>,
    local_stack: Vec<FxHashSet<String>>,
    /// Stable identities parallel to `local_stack`. Scope depth alone is not
    /// an identity: sibling/nested blocks can reuse a depth while shadowing.
    lexical_scope_ids: Vec<usize>,
    /// Lexical parent for each stable scope identity. Alias resolution needs
    /// this rather than display scope strings: sibling functions can share a
    /// display name while still binding different outer aliases.
    lexical_scope_parents: FxHashMap<usize, Option<usize>>,
    next_lexical_scope_id: usize,
    type_local_stack: Vec<FxHashSet<String>>,
    type_parameter_stack: Vec<FxHashSet<String>>,
    /// Local-stack indices that own `var` declarations. Function bodies and
    /// class static blocks each establish an independent var environment.
    var_scope_stack: Vec<usize>,
    exported_functions: FxHashSet<String>,
    exported_resource_roots: FxHashSet<String>,
    exported_resource_scopes: FxHashSet<String>,
    collect_resource_roots: bool,
    exported_type_scopes: FxHashSet<String>,
    callable_scopes: FxHashSet<String>,
    class_scopes: FxHashSet<String>,
    export_depth: usize,
    closed_registry_reads: FxHashSet<u32>,
    closed_registry_call_callee: Option<u32>,
    has_unknown_top_level_call: bool,
    anonymous_scope_count: usize,
    known_function_scopes: FxHashSet<String>,
    imported_bindings: FxHashSet<String>,
    predeclared_imported_bindings: FxHashSet<String>,
    hoisted_non_nullable_type_import: bool,
    call_import_bindings: Vec<ImportedBinding>,
    /// Recognized immutable CommonJS locals, keyed by their lexical owner.
    commonjs_bindings: FxHashMap<usize, FxHashSet<String>>,
    predeclared_commonjs_bindings: FxHashMap<usize, FxHashSet<String>>,
    created_requires: CreatedRequireState,
    call_export_bindings: Vec<ExportedBinding>,
    callable_aliases: Vec<CallableAliasBinding>,
    callable_alias_index: Vec<FxHashMap<String, usize>>,
    callable_binding_ids: Vec<FxHashSet<String>>,
    callable_bindings: Vec<FxHashMap<String, CallableId>>,
    reassigned_callable_binding_ids: Vec<FxHashSet<String>>,
    star_reexport_specifiers: Vec<String>,
    suppress_imports: bool,
    collect_suppressed_runtime_imports: bool,
    /// Depth where an exported initializer's direct dynamic import stays reachable.
    runtime_reachable_base_depth: Option<usize>,
    later_exported_type_names: FxHashSet<String>,
    held_client_slots: extract_held_client_block_scopes::PendingScopes,
    // (loop end, connect start) for checkouts carried into another iteration.
    held_client_back_edges: extract_held_client_promise_join::BackEdges,
    checkout_methods: std::sync::Arc<[String]>,
    factory_end_groups: std::sync::Arc<[std::sync::Arc<[String]>]>,
    held_client_covered: FxHashSet<usize>,
    fresh_releases: FxHashMap<u32, extract_held_client_closure::fresh::Proof>,
    held_client_guarded: FxHashSet<CallableId>,
}
include!("extract_collector_maps.rs");
include!("extract_collector_state.rs");
