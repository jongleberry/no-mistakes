#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallbackFacts {
    /// Callback projections keyed by call span and normalized argument index.
    pub arguments: FxHashMap<(u32, u32, usize), ValueExpression>,
    pub dynamic_member_arguments: FxHashSet<(u32, u32, usize)>,
    /// Callback alternatives retained separately from ordinary value bindings.
    pub bindings: FxHashMap<usize, FxHashMap<String, ValueExpression>>,
    /// Stored and returned callable values, ordered by source offset per owner.
    pub escapes: FxHashMap<Option<CallableId>, Vec<CallbackEscape>>,
    pub discarded_calls: FxHashSet<(u32, u32)>,
    pub generators_with_simple_parameters: FxHashSet<CallableId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackEscape {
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
