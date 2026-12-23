use super::QueueDefaultOptions;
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
}
