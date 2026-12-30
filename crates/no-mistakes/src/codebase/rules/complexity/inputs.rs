use super::RULE_ID;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::{bail, Result};
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, reread_source, unanalyzable_source};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod native_input;
mod rust_input;
use native_input::native_input;
use rust_input::rust_input;

#[doc(hidden)]
pub struct CollectedFileComplexity {
    pub file: String,
    pub(super) skipped_generated: bool,
    pub functions: Vec<FunctionComplexity>,
    pub unanalyzable: Vec<RuleFinding>,
}

pub fn is_ts_js_source(path: &Path) -> bool {
    if !crate::codebase::dependencies::extract::is_indexable(path) {
        return false;
    }
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    !(name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts"))
}

pub fn is_rust_source(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("rs")
}

pub fn is_supported_source(path: &Path) -> bool {
    is_ts_js_source(path)
        || is_rust_source(path)
        || matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("cs" | "swift" | "kt" | "kts" | "java" | "rb" | "php" | "go" | "py")
        )
}

pub fn collect_inputs(
    root: &Path,
    files: &[PathBuf],
    count_optional_chaining: bool,
    include_generated: bool,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<Vec<CollectedFileComplexity>> {
    files
        .par_iter()
        .filter(|path| is_supported_source(path))
        .map(|path| {
            let input = collect_single_file(
                root,
                path,
                count_optional_chaining,
                include_generated,
                facts,
                sources,
            )?;
            if let Some(index) = input
                .functions
                .iter()
                .find(|f| f.alternate_lines.iter().any(Option::is_some))
                .and_then(|_| sources.suppressions_for_path(path))
            {
                index.record_complexity_lines(&input.functions);
            }
            Ok(input)
        })
        .collect()
}

fn collect_single_file(
    root: &Path,
    path: &Path,
    count_optional_chaining: bool,
    include_generated: bool,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<CollectedFileComplexity> {
    let file = relative_slash_path(root, path);
    let generated = |source: &str| {
        crate::codebase::generated_sources::has_generated_header_marker(path, source)
    };
    if is_ts_js_source(path) {
        // TS scoring uses prepared facts. Leave unreadable files to the fact diagnostics.
        if !include_generated && reread_source(sources, path).is_some_and(|text| generated(&text)) {
            return Ok(skipped(file));
        }
        let Some(file_facts) = facts.and_then(|facts| facts.ts.get(path)) else {
            bail!("{RULE_ID}: missing prepared facts for {file}");
        };
        if let Some(reason) = &file_facts.parse_error {
            let mut finding =
                unanalyzable_source(root, path, RULE_ID, "failed to parse TS/JS source");
            if SourceStore::is_skip_reason(reason) {
                finding.message = format!("cannot verify {RULE_ID}: {reason}");
            }
            return Ok(CollectedFileComplexity {
                skipped_generated: false,
                file,
                functions: Vec::new(),
                unanalyzable: vec![finding],
            });
        }
        let collected = if count_optional_chaining {
            file_facts.complexity.optional_chaining.as_ref()
        } else {
            file_facts.complexity.standard.as_ref()
        };
        let Some(functions) = collected else {
            bail!("{RULE_ID}: missing prepared complexity projection for {file}");
        };
        return Ok(CollectedFileComplexity {
            skipped_generated: false,
            file,
            functions: functions.clone(),
            unanalyzable: Vec::new(),
        });
    }
    let ext = path.extension().and_then(|e| e.to_str());
    let read = if matches!(
        ext,
        Some("cs" | "py" | "php" | "rb" | "java" | "kt" | "kts")
    ) {
        crate::codebase::lang_frontends::source_text::read_frontend_source(path, sources)
    } else {
        sources.read_path(path)
    };
    let source = match read {
        Ok(source) => source,
        Err(error) => {
            return Ok(CollectedFileComplexity {
                skipped_generated: false,
                file,
                functions: Vec::new(),
                unanalyzable: vec![read_failure(root, path, RULE_ID, &error)],
            });
        }
    };
    // Match against the scorer's decoded text, including UTF-16 C#.
    if !include_generated && generated(&source) {
        return Ok(skipped(file));
    }
    if !is_rust_source(path) {
        let result = sources.native_complexity(path, &source, &file, count_optional_chaining);
        return Ok(native_input(root, path, file, result));
    }
    let result = sources.rust_complexity(path, &source, &file);
    Ok(rust_input(root, path, file, result))
}

/// Keep the path for stale baseline auditing without scoring any functions.
fn skipped(file: String) -> CollectedFileComplexity {
    CollectedFileComplexity {
        file,
        skipped_generated: true,
        functions: Vec::new(),
        unanalyzable: Vec::new(),
    }
}
