use super::{FunctionCall, FxHashSet, FxHashMap, prepared_receivers, ScopedNameMap, ValueBinding, ValueParameter, CallableId, ValueExpression, ValueCall, ResolvedCallSite, CallableResolutionIndexes, TsFactLookup, InvocationKind};

#[derive(Clone, Default)]
pub(in super::super) struct FlowFileIndex {
    pub(in super::super) builtin_callbacks: Vec<FunctionCall>,
    pub(super) forwarded_callbacks: FxHashSet<u32>,
    pub(super) native_callbacks: FxHashSet<u32>,
    pub(super) callable_value_uses: Option<std::sync::Arc<FxHashMap<usize, FxHashSet<String>>>>,
    pub(super) synthetic_callbacks: FxHashSet<String>,
    pub(super) immediate_factory_results: FxHashSet<(u32, u32)>,
    pub(super) receiver_mutations:
        Option<std::sync::Arc<prepared_receivers::PreparedReceiverMutations>>,
    pub(super) possible_receiver_mutations:
        Option<std::sync::Arc<prepared_receivers::PreparedReceiverMutations>>,
    pub(in super::super) bindings: ScopedNameMap<ValueBinding>,
    pub(super) for_of_escapes: Option<std::sync::Arc<crate::codebase::dependencies::extract::ForOfEscapes>>,
    pub(super) for_of_calls: FxHashMap<u32, ValueBinding>,
    pub(in super::super) parameters: ScopedNameMap<ValueParameter>,
    pub(in super::super) returns: FxHashMap<CallableId, Vec<ValueExpression>>,
    pub(in super::super) calls: FxHashMap<(u32, u32), std::sync::Arc<ValueCall>>,
    pub(super) sites: FxHashMap<u32, super::file_index::SiteKeys>,
    pub(super) scopes: FxHashMap<CallableId, String>,
    pub(super) async_callables: FxHashSet<CallableId>,
    pub(super) generator_callables: FxHashSet<CallableId>,
}
pub(super) type ParameterInputs = FxHashMap<(std::path::PathBuf, CallableId), Vec<ParameterInput>>;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ParameterInput {
    pub(super) file: std::path::PathBuf,
    pub(super) offset: u32,
    pub(super) callee: String,
    pub(super) synthetic_callback: bool,
    pub(super) callback: bool,
    pub(super) top_level: bool,
}
impl ParameterInput {
    pub(super) fn from_site(
        site: &ResolvedCallSite,
        indexes: &CallableResolutionIndexes,
        facts: &dyn TsFactLookup,
    ) -> Self {
        Self {
            callback: site.invocation == InvocationKind::Callback
                && !indexes.file(facts, &site.file).is_some_and(|index| {
                    index.values.forwarded_callbacks.contains(&site.offset)
                }),
            top_level: site.caller_id.is_none(),
            file: site.file.to_path_buf(),
            offset: site.offset,
            callee: site.source_callee.to_string(),
            synthetic_callback: site.invocation == InvocationKind::Callback
                && indexes.file(facts, &site.file).is_some_and(|index| {
                    !index.values.native_callbacks.contains(&site.offset) && index
                        .values
                        .synthetic_callbacks
                        .contains(site.source_callee.as_ref())
                }),
        }
    }
}
