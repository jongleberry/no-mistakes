use no_mistakes_ts_facts::ast::with_program;
use serde::Serialize;
use std::path::Path;

mod ast;
mod bindings;
mod cache_imports;
mod config;
mod const_values;
mod fetch_options;
pub mod low;
mod mutations;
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

pub fn evaluate_files(
    root: &Path,
    files: &[std::path::PathBuf],
    target_roots: &[std::path::PathBuf],
    matches: impl Fn(&Path) -> bool + Sync,
    policy: no_mistakes_rule_kernel::config::analysis_policy::EffectiveRuleAnalysis,
) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    use no_mistakes_rule_kernel::config::analysis_policy::{Effort, Unanalyzable};
    use rayon::prelude::*;
    files
        .par_iter()
        .filter(|path| {
            target_roots
                .iter()
                .any(|target_root| path.starts_with(target_root))
                && matches(path)
        })
        .flat_map(|path| {
            let Ok(source) = std::fs::read_to_string(path) else {
                return Vec::new();
            };
            let Ok(cache_facts) = (if policy.effort == Effort::Low {
                no_mistakes_ts_facts::ast::with_program(path, &source, |program, _| {
                    low::extract_program(path, &source, program)
                })
            } else {
                extract(path, &source)
            }) else {
                return Vec::new();
            };
            let selected = cache_facts
                .into_iter()
                .filter(|fact| {
                    !fact.unanalyzable
                        || matches!(
                            policy.unanalyzable,
                            Unanalyzable::Report | Unanalyzable::Error
                        )
                })
                .collect::<Vec<_>>();
            rendering::findings_for_file(root, path, &source, &selected, false)
        })
        .collect::<Vec<_>>()
}

#[cfg(test)]
mod config_shapes_tests;
pub mod prepared;
#[cfg(test)]
mod prepared_tests;

#[cfg(test)]
mod evaluation_tests;
#[cfg(test)]
mod extraction_tests;
#[cfg(test)]
mod mutation_escape_tests;
#[cfg(test)]
mod next_config_tests;
#[cfg(test)]
mod spread_order_tests;
#[cfg(test)]
mod tests;
