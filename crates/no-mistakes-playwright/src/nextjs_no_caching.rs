use no_mistakes_ts_facts::ast::with_program;
use serde::Serialize;
use std::path::Path;

mod ast;
mod bindings;
mod cache_imports;
mod config;
mod const_values;
pub mod low;
mod patterns;
pub mod rendering;
mod visitor;
mod visitor_scope;
mod visitor_visit;

pub use ast::{extract_program, finish_visitor, prepare_visitor};
pub use visitor::NextjsCachingVisitor;

pub const RULE_ID: &str = "nextjs-no-caching";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NextjsCachingFinding {
    pub line: usize,
    pub message: String,
    #[serde(skip)]
    pub unanalyzable: bool,
}

pub fn extract(path: &Path, source: &str) -> anyhow::Result<Vec<NextjsCachingFinding>> {
    with_program(path, source, |program, _| {
        extract_program(path, source, program)
    })
}

#[cfg(test)]
mod config_shapes_tests;
#[cfg(test)]
mod extraction_tests;
#[cfg(test)]
mod next_config_tests;
#[cfg(test)]
mod tests;
