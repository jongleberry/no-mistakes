//! Evaluate prepared OFFSET clauses without re-reading SQL or source files.
use no_mistakes_postgres_engine::{
    embedded::recovered_sql_may_select, no_offset::sites, EmbeddedSqlCall, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::{OffsetUse, SqlOffsetFact};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::FxHashMap;

pub const RULE_ID: &str = "postgres-no-offset";

pub fn violates(statement: &SqlStatementFileFacts) -> bool {
    sites(statement).next().is_some()
}

/// A verified prefix can still have an opaque tail containing OFFSET.
pub fn uncertain(statement: &SqlStatementFileFacts, call: &EmbeddedSqlCall) -> bool {
    !violates(statement)
        && call.is_unanalyzable()
        && recovered_sql_may_select(call.sql_text.as_deref())
}

/// Variants at the same physical site share one baseline target within a file.
#[derive(Default)]
pub struct Ordinals {
    positions: FxHashMap<usize, usize>,
    count: usize,
}

impl Ordinals {
    pub fn occurrence(&mut self, position: Option<usize>) -> usize {
        let mut add = || {
            self.count += 1;
            self.count
        };
        match position {
            Some(pos) => *self.positions.entry(pos).or_insert_with(add),
            None => add(),
        }
    }
}

pub fn unanalyzable(file: &str, call: &EmbeddedSqlCall) -> RuleFinding {
    let line = call.line.max(1) as usize;
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: executed SQL is not statically recoverable, so an OFFSET in a dynamic SELECT cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore"
        ),
        import: None,
        target: Some("unanalyzable".to_string()), uncovered_lines: Vec::new()
    }
}

pub fn finding(file: &str, offset: &SqlOffsetFact, ordinal: usize) -> RuleFinding {
    let line = offset.line.max(1);
    let text = match offset.kind {
        OffsetUse::Zero => "OFFSET 0 used as an optimizer fence; use a MATERIALIZED CTE (WITH x AS MATERIALIZED (...))",
        OffsetUse::Other => "do not use SQL OFFSET; use cursor pagination, LIMIT + 1, COUNT, EXISTS, or ROW_NUMBER() instead",
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {text}"),
        import: None,
        target: Some(if ordinal == 1 {
            "offset".to_string()
        } else {
            format!("offset#{ordinal}")
        }),
    }
}

#[cfg(test)]
mod tests;

mod options;
pub use options::{compile_options, CompiledOptions, Options};
pub mod low;
