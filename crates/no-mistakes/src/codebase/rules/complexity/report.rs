use super::inputs::collect_inputs;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_metrics::FunctionComplexity;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Unanalyzable source entry reported by the programmatic complexity report API.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComplexityUnanalyzableFile {
    pub file: String,
    pub reason: String,
}

/// Structured per-function cyclomatic complexity report for programmatic/N-API callers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComplexityReport {
    pub files_analyzed: usize,
    pub functions: Vec<FunctionComplexity>,
    pub unanalyzable: Vec<ComplexityUnanalyzableFile>,
}

/// Collects a deterministic per-function complexity report from prepared TS facts and `SourceStore`.
pub fn collect_report(
    root: &Path,
    files: &[PathBuf],
    count_optional_chaining: bool,
    include_generated: bool,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<ComplexityReport> {
    let inputs = collect_inputs(
        root,
        files,
        count_optional_chaining,
        include_generated,
        facts,
        sources,
    )?;
    let mut functions = Vec::new();
    let mut unanalyzable = Vec::new();
    let mut files_analyzed = 0usize;
    for input in inputs {
        files_analyzed += usize::from(!input.skipped_generated && input.unanalyzable.is_empty());
        functions.extend(input.functions);
        unanalyzable.extend(input.unanalyzable.into_iter().map(|finding| {
            ComplexityUnanalyzableFile {
                file: input.file.clone(),
                reason: finding.message,
            }
        }));
    }
    functions.sort_by(|a, b| {
        (&a.file, a.start_line, a.end_line, &a.name).cmp(&(
            &b.file,
            b.start_line,
            b.end_line,
            &b.name,
        ))
    });
    unanalyzable.sort();
    Ok(ComplexityReport {
        files_analyzed,
        functions,
        unanalyzable,
    })
}
