use super::{LocalCheck, QueueDefaultOptions};
use std::collections::{HashMap, HashSet};

/// What queues outside variable declarations add to a file's facts.
#[derive(Debug, Default, Clone)]
pub struct ClassFieldFacts {
    /// Constructor defaults of queues that no variable or field owns. They are
    /// judged themselves and never supply the defaults of a producer.
    pub unbound_defaults: Vec<QueueDefaultOptions>,
    /// Field ids that are queues without a known source.
    pub unresolved: HashSet<u32>,
    /// Untyped field ids that alias an import, which may not be a queue.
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

/// The export name of a default import that a field or `const` holds. Lookup
/// follows `export default <name>` for it, which other imports do not.
pub(crate) const BOUND_DEFAULT: &str = "bound:default";
