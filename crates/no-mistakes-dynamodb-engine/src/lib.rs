//! Static DynamoDB SDK analysis and runtime access budget checking for no-mistakes.

#![deny(clippy::redundant_clone)]

pub mod budgets;
mod carriers;
pub(crate) mod control_flow_shared;
pub mod evaluate;
mod fact_merge;
pub mod facts;
mod flow_index;
pub mod go;
pub mod key_condition;
pub mod native;
mod native_retry;
pub mod python;
pub mod rust;
pub mod schema;
pub mod ts;

use facts::DynamoFileFacts;
use rayon::prelude::*;
use std::path::Path;

/// Extract static DynamoDB facts from a single source file (`ts`/`tsx`/`js`/`jsx`/`mts`/`cts`/`mjs`/`cjs`/`rs`/`go`/`py`/`cs`/`swift`).
pub fn extract_file_facts(
    path: &Path,
    rel_path: &str,
    source: &str,
    custom_wrappers: &[String],
) -> Option<DynamoFileFacts> {
    let ext = path.extension().and_then(|e| e.to_str())?;
    if let Some(lang) = native::language(path) {
        Some(native::extract(lang, rel_path, source))
    } else if ext == "go" {
        let tree = go::syntax::parse(source);
        Some(go::extract(
            rel_path,
            source,
            tree.as_ref().map(tree_sitter::Tree::root_node),
        ))
    } else if ext == "py" {
        let module = python::syntax::parse(source);
        Some(python::extract(rel_path, source, module.as_ref()))
    } else if ext == "rs" {
        Some(rust::extract_rust_file_facts(
            rel_path,
            source,
            custom_wrappers,
        ))
    } else if matches!(
        ext,
        "ts" | "tsx" | "js" | "jsx" | "mts" | "cts" | "mjs" | "cjs"
    ) {
        Some(ts::extract_ts_file_facts(
            path,
            rel_path,
            source,
            custom_wrappers,
        ))
    } else {
        None
    }
}

/// Extract static DynamoDB facts in parallel for pre-loaded `(path, rel_path, source)` inputs.
pub fn extract_loaded_files_facts(
    inputs: &[(&Path, &str, &str)],
    custom_wrappers: &[String],
) -> Vec<DynamoFileFacts> {
    let mut facts: Vec<DynamoFileFacts> = inputs
        .par_iter()
        .filter_map(|(path, rel, src)| extract_file_facts(path, rel, src, custom_wrappers))
        .collect();
    facts.sort_by(|a, b| a.file.cmp(&b.file));
    facts
}
