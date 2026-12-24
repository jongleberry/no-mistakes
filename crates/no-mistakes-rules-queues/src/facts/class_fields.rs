use super::{LocalCheck, QueueDefaultOptions};
use std::collections::HashSet;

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
}

/// A fact about a call that names no receiver.
#[derive(Debug, Clone)]
pub enum HeldNote {
    Check(LocalCheck),
    DebounceAbstention(usize),
}
