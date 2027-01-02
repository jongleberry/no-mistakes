use super::{LocalCheck, QueueDefaultOptions};
use std::collections::{HashMap, HashSet};

/// What queues outside variable declarations add to a file's facts.
#[derive(Debug, Default, Clone)]
pub struct ClassFieldFacts {
    pub(crate) members: MemberIndex,
    /// Constructor defaults of queues that no variable or field owns. They are
    /// judged themselves and never supply the defaults of a producer.
    pub unbound_defaults: Vec<QueueDefaultOptions>,
    /// Field ids that are queues without a known source.
    pub unresolved: HashSet<u32>,
    /// Untyped import aliases and member read IDs whose tentative sends
    /// should be dropped, including non-queues and reads replaced by flow jobs.
    pub imported: HashSet<u32>,
    /// Notes of calls on such a field, kept until the import is resolved.
    pub held: Vec<(u32, HeldNote)>,
    /// Per queue name, the flow jobs recorded through a flow producer field.
    pub flow_queues: HashMap<String, usize>,
}

/// A fact about a call that names no receiver.
#[derive(Debug, Clone)]
pub enum HeldNote {
    Check(LocalCheck),
    DebounceAbstention(usize),
}

/// Key for `export default new Queue(...)`, which has no binding, and for a
/// default import held by a field or `const`. `export default <name>` is also
/// recorded under `"default"` so a direct default import finds the same queue.
pub const BOUND_DEFAULT: &str = "bound:default";

#[derive(Debug, Default, Clone)]
pub(crate) struct Members {
    pub classes: HashMap<String, usize>,
    pub values: HashMap<String, Owner>,
    pub fields: HashMap<(usize, String), Member>,
    pub flows: HashSet<u32>,
    pub origins: HashMap<u32, (std::path::PathBuf, u32)>,
    pub namespace: HashMap<u32, String>,
    pub workers: Vec<(usize, u32)>,
    pub reads: HashMap<u32, (Owner, Option<String>)>,
    /// Imports reached from a local owner, before its identity became uncertain.
    pub sources: HashMap<u32, Vec<String>>,
    /// Shared import tables retain erased bindings for type-aware analyses.
    pub type_only_imports: HashSet<String>,
    /// Job-state checks also use type annotations, but a wrapper needs a runtime value.
    pub runtime_queue_package: bool,
    pub queue_factory_or_require: bool,
    pub unknown_commonjs: bool,
    pub flow_calls: HashMap<u32, Vec<super::ProducerSite>>,
}

/// Absence from the queue plan alone says nothing about a field's value.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Member {
    Candidate(u32),
    Other,
}

impl Members {
    pub fn field(&self, index: usize, is_static: bool, key: Option<&str>) -> Option<Member> {
        let key = key?;
        let name = if is_static {
            format!("static {key}")
        } else {
            key.to_owned()
        };
        self.fields.get(&(index, name)).copied()
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Owner {
    Uncertain,
    Local(usize, bool),
    Import(String, bool),
}

/// Most analyzed files have no queue members. Keep their empty maps out of
/// the shared file payload and allocate only when recording the first fact.
#[derive(Debug, Clone, Default)]
pub(crate) struct MemberIndex(Option<Box<Members>>);

impl std::ops::Deref for MemberIndex {
    type Target = Members;

    fn deref(&self) -> &Members {
        static EMPTY: std::sync::LazyLock<Members> = std::sync::LazyLock::new(Members::default);
        self.0.as_deref().unwrap_or(&EMPTY)
    }
}

impl std::ops::DerefMut for MemberIndex {
    fn deref_mut(&mut self) -> &mut Members {
        self.0.get_or_insert_default()
    }
}

impl ClassFieldFacts {
    /// Return whether the binding disappears at runtime.
    pub(crate) fn record_import(
        &mut self,
        specifier: &oxc_ast::ast::ImportDeclarationSpecifier<'_>,
        type_only: bool,
    ) -> bool {
        use oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier;
        let erased =
            type_only || matches!(specifier, ImportSpecifier(s) if s.import_kind.is_type());
        if erased {
            self.members
                .type_only_imports
                .insert(specifier.local().name.to_string());
        }
        erased
    }
}
