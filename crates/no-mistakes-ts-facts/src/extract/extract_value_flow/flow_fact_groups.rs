#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenMemberValue {
    pub owner: Option<CallableId>,
    pub offset: u32,
    pub member: Option<String>,
    pub value: ValueExpression,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultRange {
    pub span: std::ops::Range<u32>,
    pub slot: usize,
    pub path: Vec<(String, Option<ValueExpression>)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PromiseResolveWrites {
    pub any: bool,
    pub sync_top_level: bool,
    pub post_await_top_level: bool,
    pub in_callable: bool,
    pub first_top_level_await: Option<u32>,
    pub unconditional_top_level_await_end: Option<u32>,
    pub has_top_level_exec: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallbackFacts {
    /// JSX opening elements indexed into symbol_references, with their source offsets.
    pub jsx_renders: Vec<(usize, u32)>,
    /// Direct calls of named exports destructured from awaited imports (specifier, export, offset).
    pub startup_import_calls: Vec<(String, String, u32)>,
    /// Earliest suspension boundary in each callable, after evaluating its operand.
    pub first_await_end: FxHashMap<CallableId, u32>,
    /// Callables whose traversal has crossed an unconditional suspension.
    pub suspended_installers: FxHashSet<CallableId>,
    /// Writers reachable before a mandatory suspension on a direct call.
    pub promise_writers: FxHashSet<CallableId>,
    /// Reference offsets for local const receivers with an inline fallback.
    /// A third reference invalidates the two-projection proof.
    pub paired_object_reads: FxHashMap<usize, FxHashMap<String, Vec<u32>>>,
    /// A private callable referenced more than once may also reach an override.
    pub reused_callables: FxHashMap<usize, FxHashSet<String>>,
    /// Callback projections keyed by call span and normalized argument index.
    pub arguments: FxHashMap<(u32, u32, usize), ValueExpression>,
    /// Normalized spread slots: `true` for expandable parameter spreads, `false` for opaque `Function.prototype.call` spreads.
    pub spread_arguments: FxHashMap<(u32, u32, usize), bool>,
    pub defined_literals: FxHashSet<(u32, u32, usize)>,
    pub dynamic_member_arguments: FxHashSet<(u32, u32, usize)>,
    /// Facts about global `Promise.resolve` writes and top-level awaits in the module.
    pub promise_resolve: PromiseResolveWrites,
    /// Unconditional top-level `await import("literal")` and `require("literal")`
    /// loads in source order, recording `(specifier, kind, completed_end_offset)`.
    pub top_level_runtime_loads: Vec<(String, ImportKind, u32)>,
    /// Invocation overrides for expressions whose escape facts include dynamic receivers.
    pub invocation_arguments: FxHashMap<(u32, u32, usize), ValueExpression>,
    pub invocation_bindings: FxHashMap<usize, FxHashMap<String, ValueExpression>>,
    /// Callback alternatives retained separately from ordinary value bindings.
    pub bindings: FxHashMap<usize, FxHashMap<String, ValueExpression>>,
    /// Stored and returned callable values, ordered by source offset per owner.
    pub escapes: FxHashMap<Option<CallableId>, Vec<CallbackEscape>>,
    /// Values written to members of local bindings, keyed by `(scope, binding_name)`.
    pub written_member_values: FxHashMap<(usize, String), Vec<WrittenMemberValue>>,
    /// Calls immediately consumed by an array spread.
    pub array_spread_calls: FxHashSet<u32>,
    /// Indices in ValueFlowFacts::returns with array shape but unknown elements.
    pub spread_array_returns: FxHashSet<usize>,
    /// Default spans, argument slots and binding paths in source order.
    pub initializer_ranges: FxHashMap<CallableId, Vec<DefaultRange>>,
    pub discarded_calls: FxHashSet<(u32, u32)>,
    /// Synchronous factories whose closures only calculate with private numeric state.
    pub arithmetic_factories: FxHashSet<CallableId>,
    pub generators_with_simple_parameters: FxHashSet<CallableId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackEscape {
    pub start: u32,
    pub end: u32,
    pub offset: u32,
    pub line: u32,
    pub value: ValueExpression,
    pub opaque: bool,
}

#[cfg(feature = "test-instrumentation")]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplacementChecks {
    pub statement_checks: usize,
    pub expression_checks: usize,
    pub expression_guard_entries: usize,
    pub region_frames: usize,
    pub loop_classifications: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterInitializer {
    pub slot: usize,
    pub span: std::ops::Range<u32>,
    /// Only the outer call is guaranteed when the default runs. An argument
    /// may itself contain conditional calls.
    pub direct_call: Option<u32>,
}
