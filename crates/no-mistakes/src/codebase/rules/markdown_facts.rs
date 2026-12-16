pub use no_mistakes_rules_quality::markdown_facts::{MarkdownFactMap, MarkdownFactPlan};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "markdown_facts/tests.rs"]
mod tests;
