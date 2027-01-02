mod host;
pub use host::{HeadFile, HeadHost, HeadInput};
// Original syntax proofs for annotation low effort; no helper value evaluation.
mod append;
mod conditional;
mod text;
use std::collections::BTreeMap;
mod append_constants;
mod assignments;
pub mod async_returns;
mod bindings;
mod branch_assignments;
pub mod callback_heads;
mod captured_prefix;
mod collect;

mod diagnostics;
pub mod effects;
mod factory_roots;
mod finite_comments;
mod finite_returns;
mod fresh_builders;
pub mod helper_heads;
mod helper_records;
pub mod import_gate;
mod import_projection;
mod literal_helpers;
pub use literal_helpers::has_builtin_import;
mod literal_tables;
mod lookup;
mod loop_carried;
mod loop_word;
mod low_proofs;
mod namespace_heads;
mod parameter_heads;
mod primitive_results;
mod returned_params;
pub use loop_word::{prepare_loop_heads, PreparedLoopHeads};
#[cfg(test)]
#[path = "heads/forwarding_tests.rs"]
mod forwarding_tests;
mod string_prefix;
mod syntax;
mod tag_constants;
#[cfg(test)]
mod tests;

mod trusted_append;

pub type Span = (u32, u32);
/// Provisional executor calls supply helper heads but never safe builder uses.
#[derive(Default)]
pub struct HeadCallSpans {
    /// Verified module constants and their file contents, for low-effort annotation checks.
    pub file_queries: Vec<(Span, std::sync::Arc<str>)>,
    pub confirmed: crate::fx::FxHashSet<Span>,
    pub pending: crate::fx::FxHashSet<Span>,
    /// Forwarded applications: outer call span to SQL argument index. A
    /// rejected shape whose SQL position is not proof-ready uses `usize::MAX`.
    pub forwarded_sql_slots: crate::fx::FxHashMap<Span, usize>,
}

pub use super::HeadProof;
#[derive(Clone, Debug, Default)]
pub struct AnnotationHeads {
    pub arguments: BTreeMap<Span, String>,
    pub calls: BTreeMap<Span, HeadProof>,
    pub exported_helpers: BTreeMap<String, HeadProof>,
    pub exported_values: BTreeMap<String, HeadProof>,
    pub exported_records: BTreeMap<String, helper_records::Summary>,
    pub pending_imports: Vec<helper_heads::Pending>,
    pub pending_namespaces: Vec<namespace_heads::Pending>,
    pub exported_effects: BTreeMap<String, effects::Signature>,
    pub effect_summaries: BTreeMap<String, effects::Summary>,
    pub pending_effects: Vec<effects::Pending>,
    pub exported_callbacks: BTreeMap<String, callback_heads::Summary>,
    pub pending_callbacks: Vec<callback_heads::Pending>,
    pub exported_returned_params: std::collections::BTreeSet<String>,
    pub exported_async_returns: BTreeMap<String, async_returns::Summary>,
    pub pending_async_returns: Vec<async_returns::Pending>,
    pub pending_returned_params: Vec<returned_params::Pending>,
    pub conditional_effects: Vec<effects::Conditional>,
    pub import_gated_finite: Vec<Span>,
    pub loop_carried_missing: BTreeMap<Span, Vec<Option<String>>>,
    helper_calls: Option<BTreeMap<Span, literal_helpers::HelperProof>>,
    pub trusted_append_calls: crate::fx::FxHashSet<Span>,
}
pub use collect::collect_prepared;

pub use import_projection::project;

#[cfg(test)]
mod test_input;
