pub use provenance::UNRESOLVED;
pub mod baseline;
mod commands;
mod eval;
mod functions;
mod matchers;
mod names;
mod provenance;
mod scan;

use super::{config::Options, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn scan_source(
    display: String,
    source: &str,
    options: &Options,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    scan_parsed(display, syn::parse_file(source).as_ref(), options)
}

pub fn scan_parsed(
    display: String,
    syntax: Result<&syn::File, &syn::Error>,
    options: &Options,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    match syntax {
        Ok(parsed) => (scan::scan_file(&display, parsed, options), Vec::new()),
        Err(error) => (
            Vec::new(),
            vec![RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: display,
                line: error.span().start().line.max(1),
                message: format!("failed to parse Rust file for {RULE_ID}: {error}"),
                import: None,
                target: Some("unanalyzable".to_string()),
            }],
        ),
    }
}
