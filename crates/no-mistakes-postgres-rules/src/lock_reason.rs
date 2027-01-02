use no_mistakes_postgres_engine::lock_inventory::LockHelperNames;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod comment;
pub use comment::DEFAULT_MARKER;
mod comments_index;
pub use comments_index::ordering::{source_waivers, SourceWaiver};
mod embedded;
pub mod findings;
mod fragments;
pub use fragments::FragmentReasons;
mod gaps;
pub mod ratchet;
mod scan;
mod site_identity;
mod typescript;
pub use embedded::{documented_row_lock_coverage, is_unresolved_call, HandOffs};
pub use gaps::statement_is_judged;
pub use scan::check_native;
pub use typescript::TypeScriptFile;

pub struct Policy<'a> {
    pub marker: &'a str,
    pub helpers: &'a LockHelperNames,
}

pub const RULE_ID: &str = "postgres-lock-reason";

pub fn finding(file: String, line: usize, message: String, target: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file,
        line: line.max(1),
        message,
        target: Some(target),
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
