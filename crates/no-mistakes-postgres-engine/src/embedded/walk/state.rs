mod collected;
use super::super::relative::{PendingRelativeCall, PendingRelativeSpan};
use super::super::{helpers, scoped_bindings::ScopedExecutors};
use super::executors::MemberQueryProof;
use super::resolve;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlFragment, EmbeddedSqlKind};
use crate::fx::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::num::NonZeroU32;
mod collect;
pub(crate) use collected::CollectedCalls;
mod forwarded;
mod fragment;
pub(crate) mod shared;
pub(crate) use collect::collect_calls;
use forwarded::ForwardedState;
#[derive(Clone)]
pub(super) struct FrozenAlias {
    pub(super) scope: usize,
    pub(super) name: String,
    pub(super) local: String,
    pub(super) span: u32,
    pub(super) args: Vec<helpers::SiteArg>,
}

#[derive(Clone)]
pub(crate) struct BindingState {
    pub(super) value_identity: Option<NonZeroU32>,
    pub(super) builder_identity: Option<NonZeroU32>,
    pub(super) builder_effect_revision: u64,
    pub(super) condition_key: Option<(u64, u32)>,
    pub(super) variants: Option<Vec<super::variants::Recovered>>,
    pub(crate) sql: Option<String>,
    pub(crate) kind: EmbeddedSqlKind,
    pub(crate) line: u32,
    /// `None`: ineligible; `Some(false)`: pending proof; `Some(true)`: proven.
    pub(super) executor_alias: Option<bool>,
    pub(crate) initialized: bool,
    pub(crate) sql_builder: bool,
    /// Forms limit hit on this binding; re-noted when reused.
    pub(super) variants_limit: bool,
    pub(crate) sql_source_positions: Vec<super::super::EmbeddedSqlSourcePosition>,
}

pub(crate) struct ScopeVisitor<'a> {
    pub(super) reuse_signals: Option<&'a shared::WalkReuseSignals>,
    pub(super) file_queries: Option<&'a HashMap<u32, std::sync::Arc<str>>>,
    pub(super) outputs: Option<Box<super::outputs::State>>,
    pub(super) composed_builders: Vec<super::composed_builders::ComposedBuilder>,
    /// Branch and loop depth of each declaration, by its scope and name.
    pub(super) builder_depths: FxHashMap<(usize, String), (usize, usize)>,
    pub(super) blocks: super::composed_builders::blocks::Blocks,
    #[cfg(feature = "test-instrumentation")]
    pub(super) lock_summary_passes: usize,
    pub(super) lock_helper_applications: FxHashMap<(u32, u32), Vec<(usize, bool)>>,
    pub(super) awaited_lock_helper_calls: FxHashSet<u32>,
    pub(super) adjacent_discarded_queries: FxHashMap<u32, u32>,
    pub(super) helper_argument_capture: Option<super::lock_helpers::arguments::Capture>,
    pub(super) imported_lock_helpers: Vec<super::lock_helpers::Invocation>,
    pub(super) lock_helpers: super::lock_helpers::LockHelpers,
    pub(super) inventory_helpers: super::inventory_helpers::InventoryHelpers,
    pub(super) inventory_helper_invocations:
        Vec<super::inventory_helpers::InventoryHelperInvocation>,
    pub(super) inventory_fn_starts: FxHashMap<(usize, String), u32>,
    pub(super) incomplete_transaction_owners: FxHashSet<u32>,
    pub(super) exited_functions: FxHashSet<u32>,
    pub(super) stable_parameter_fields: FxHashMap<u32, super::stable_binds::ParameterFields>,
    pub(super) stable_primitives: FxHashSet<u32>,
    /// Inside `with (o)`, a bare name can read a property of `o`.
    pub(super) with_depth: u32,
    /// Parameters never written again: their tests must agree.
    pub(super) stable_tests: FxHashSet<u32>,
    pub(super) choice_truthy_guards: Vec<(u32, String)>,
    pub(super) const_bind_origins: FxHashMap<NonZeroU32, super::stable_binds::BindOrigins>,
    pub(super) scalar_literals: FxHashMap<NonZeroU32, String>,
    pub(crate) head_calls_only: bool,
    pub(crate) exact_sql_origins: bool,
    pub(crate) ratchet_member_sql: bool,
    pub(crate) source: &'a str,
    pub(crate) configured_module: String,
    pub(super) inputs: Option<std::sync::Arc<super::handoffs::Inputs>>,
    pub(super) method_parameters: HashSet<u32>,
    pub(super) executor_options: &'a super::super::EmbeddedSqlOptions,
    pub(crate) query_members: bool,
    pub(crate) query_binding: bool,
    pub(crate) bindings: &'a HashSet<String>,
    pub(in crate::embedded) scoped: &'a ScopedExecutors,
    pub(crate) provisional: &'a [PendingRelativeSpan],
    pub(crate) scopes: Vec<HashMap<String, BindingState>>,
    pub(super) undeclared_scopes:
        Vec<HashMap<String, super::super::scoped_bindings::UndeclaredReceiverTypes>>,
    pub(super) undeclared_executor_types: Vec<super::super::UndeclaredExecutorType>,
    pub(super) executor_methods: Vec<String>,
    pub(crate) relative_proofs: Vec<HashMap<String, u32>>,
    pub(crate) namespace_proofs: Vec<HashSet<String>>,
    pub(crate) imported_namespace_names: HashMap<String, String>,
    pub(crate) imported_value_origins: HashMap<String, (String, String)>,
    pub(crate) member_query_proof: MemberQueryProof,
    pub(super) builder_aliases: FxHashMap<String, Vec<String>>,
    pub(super) argument_effects: Vec<super::executor_arguments::ArgumentEffect>,
    pub(super) argument_frames: usize,
    pub(super) builder_reference_exemptions: Vec<u32>,
    /// Inner links of a fluent append chain already applied by its outer call.
    pub(super) consumed_links: FxHashSet<u32>,
    /// Calls whose result is discarded: whole statements, `await`/`void`,
    /// logical right-hand sides, ternary arms, and sequence parts (`walk/calls.rs`).
    pub(super) statement_calls: FxHashSet<u32>,
    pub(super) preproof_references: FxHashSet<(u32, String)>,
    pub(super) escaped_forwarded: FxHashSet<(u32, String)>,
    pub(super) forwarded_bodies: FxHashMap<(u32, String), oxc_span::Span>,
    pub(super) forwarded: ForwardedState,
    pub(super) executor_alias_refs: FxHashMap<u32, FxHashMap<String, Vec<oxc_span::Span>>>,
    pub(super) executor_reference_spans: FxHashSet<(u32, u32)>,
    pub(super) executor_direct_refs: FxHashSet<(u32, u32)>,
    pub(super) executor_invoked_refs: FxHashSet<(u32, u32)>,
    pub(crate) calls: Vec<EmbeddedSqlCall>,
    pub(super) object_queries: BTreeMap<(u32, u32), crate::embedded::ObjectQuery>,
    pub(super) query_starts: super::call_fragments::starts::QueryStarts,
    pub(super) confirmed_executors: FxHashSet<(u32, u32)>,
    pub(super) query_results: FxHashSet<u32>,
    pub(crate) call_spans: Vec<(u32, u32)>,
    /// Local names bound by value imports; a call to one is an imported helper.
    pub(crate) imported_names: FxHashSet<String>,
    /// Runtime namespace imports, independent of configured executor modules.
    pub(super) constant_namespaces: FxHashSet<String>,
    /// The `const` initializer being walked, when it is a recognized IIFE.
    pub(super) iife: Option<super::iife::Iife>,
    pub(super) fixed_loop: Option<super::imported::fixed_loop::FixedLoop>,
    pub(crate) imported_sites: RefCell<helpers::Sites>,
    pub(crate) pending_spans: BTreeMap<u32, (u32, u32)>,
    pub(crate) diagnostic_member_queries: BTreeMap<u32, crate::embedded::UnprovenMemberQuery>,
    pub(crate) pending_calls: Vec<PendingRelativeCall>,
    pub(crate) confirmed_order: Vec<u32>,
    pub(crate) next_seq: u32,
    pub(crate) track_order: bool,
    pub(crate) fragments: Vec<EmbeddedSqlFragment>,
    pub(crate) fragment_sites: Vec<Option<u32>>,
    pub(crate) fragment_variants: Vec<Vec<super::super::EmbeddedSqlVariant>>,
    pub(crate) suppress_nested_builder_fragments: usize,
    pub(crate) variant_paths: Vec<Vec<(u64, u32)>>,
    pub(super) append_decision_offs: RefCell<FxHashMap<u64, (u32, u32)>>,
    pub(super) variant_guard_owner: Option<usize>,
    /// RHS of the single optional write whose two outcomes are exhaustive.
    pub(super) optional_write: Option<oxc_span::Span>,
    pub(crate) control_depth: usize,
    pub(super) caught_effect_depth: usize,
    pub(super) caught_try: Option<(u32, usize)>,
    pub(super) try_leaving_given: Vec<super::variants::TryLeaving>,
    pub(super) break_targets: Vec<super::variants::BreakTarget>,
    pub(crate) loop_depth: usize,
    pub(super) execution_loop: Option<u32>,
    pub(super) innermost_loop: Option<u32>,
    /// A `break` here ends a loop, not a `switch`.
    pub(super) break_ends_loop: bool,
    pub(crate) function_scopes: Vec<usize>,
    pub(crate) var_scopes: Vec<usize>,
    pub(crate) functions: resolve::LocalFunctions,
    pub(crate) sql_statement_types: HashSet<String>,
    pub(crate) unproven_member_queries: Vec<crate::embedded::UnprovenMemberQuery>,
    pub(super) transaction_options: super::transaction::options::State,
    pub(super) literal_objects: super::const_literals::LiteralObjects,
    pub(super) vitest_it_imports: FxHashSet<String>,
    pub(super) finite_cases: Vec<super::finite_identifiers::FiniteCase>,
    pub(super) guarded_cases: Vec<super::guarded_sql::GuardedCase>,
    pub(super) set_intrinsic_safe: bool,
    pub(super) declaring_const: bool,
    pub(super) declaring_plain_const: bool,
    pub(super) declaring_var: bool,
    pub(super) clause_unions: FxHashSet<(usize, String)>,
    pub(crate) exported_constants: FxHashMap<String, super::super::helpers::ExportedConstant>,
    pub(crate) function_return_fragments: FxHashMap<String, crate::embedded::helpers::ReturnKind>,
    pub(crate) exported_const_records:
        FxHashMap<String, super::super::helpers::ExportedConstRecord>,
    pub(super) imported_record_escapes: FxHashSet<super::super::helpers::ImportedRecordEscape>,
    /// Advisory evidence only, keyed by builder identity across aliases.
    pub(super) unread_appends: resolve::append::UnreadAppends,
    pub(super) fragment_uses: super::imported::static_append::FragmentUses,
    pub(super) plain: super::plain_returns::PlainState,
    pub(super) call_fragment_state: super::call_fragments::CallFragmentState,
    pub(super) frozen_aliases: Vec<FrozenAlias>,
    pub(super) arrays: super::local_arrays::LocalArrays,
    pub(super) site_groups: RefCell<FxHashMap<usize, u32>>,
}

impl ScopeVisitor<'_> {
    pub(super) fn note_confirmed_span(&mut self, span: (u32, u32)) {
        self.call_spans.push(span);
        self.confirmed_executors.insert(span);
        if let Some(result) = self.functions.imported_sql_tags().awaited_result(span) {
            self.query_results.insert(result);
        }
    }
}
