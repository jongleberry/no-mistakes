#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnqueuePriority {
    Unprioritized,
    Prioritized(f64),
    Dynamic,
}
