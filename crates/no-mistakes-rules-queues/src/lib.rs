//! Queue rules over the resolved call graph.

pub mod call_graph {
    pub use no_mistakes_rule_kernel::call_graph::*;

    #[cfg(test)]
    pub(crate) mod tests;
}
pub mod queue_no_enqueue_in_transaction;
pub mod queue_rate_limit_error_delay;
