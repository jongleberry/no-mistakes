//! SQL shape checks over prepared statement facts.
pub mod catalog;
mod columns;
mod options;
pub use options::{compile_options, Options, Policy};
pub mod functions;
pub mod iteration;
pub mod lookup_inserts;
mod query_expressions;
mod replay;
pub use replay::needs_table_facts;
pub mod select_findings;
mod shapes;
pub mod statement_shapes;
#[cfg(test)]
mod tests;
pub mod unknown;
pub mod verdicts;
pub struct Evaluator<'a> {
    pub default_search_path: &'a [String],
    pub shapes: &'a BannedShapes,
    pub iteration: &'a iteration::IterationOptions,
    pub usage: Option<&'a no_mistakes_rule_kernel::allow_usage::AllowUsage>,
    pub banned_functions: &'a [functions::CompiledFunction],
}
pub use shapes::*;

pub const RULE_ID: &str = "postgres-sql-shape-policy";
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn finding(file: &str, line: usize, message: &str, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some(target.to_string()),
    }
}

use no_mistakes_postgres_engine::EmbeddedSqlOptions;
pub fn configure_embedded_profile(profile: &mut EmbeddedSqlOptions, banned_shapes: &[String]) {
    profile.track_runtime_loop_appends = banned_shapes
        .iter()
        .any(|shape| shape.eq_ignore_ascii_case(UNION_ARM_PER_ITEM));
    profile.track_lookup_key_bindings = banned_shapes
        .iter()
        .any(|shape| shape.eq_ignore_ascii_case(LOOKUP_INSERT_BEFORE_READ));
}

pub fn uses_schema_evidence(shapes: &[String]) -> bool {
    banned_shapes(shapes).is_ok_and(|shapes| shapes.uses_configured_catalog())
}

pub fn catalog_shapes_configured(shapes: &[String]) -> bool {
    shapes.iter().any(|shape| {
        [
            UPDATED_AT_SWEEP,
            DISJOINT_TARGET_OR,
            VACUOUS_NOT_NULL_OR,
            UPSERT_OVERWRITES_ALL,
        ]
        .iter()
        .any(|name| shape.eq_ignore_ascii_case(name))
    })
}
