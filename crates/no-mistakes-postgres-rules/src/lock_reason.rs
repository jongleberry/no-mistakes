use no_mistakes_postgres_engine::lock_inventory::LockHelperNames;
use no_mistakes_rule_kernel::finding::RuleFinding;

#[cfg(test)]
macro_rules! saved {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-lock-reason/unit-fixture/",
            $name
        ))
    };
}

mod comment;
pub use comment::DEFAULT_MARKER;
mod comments_index;
mod embedded;
pub mod findings;
mod gaps;
mod scan;
#[cfg(test)]
mod tests;
mod typescript;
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
