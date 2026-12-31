use super::types::{AnalyzeReportRequest, AnalyzeReportResult};
use anyhow::Result;
use no_mistakes::codebase::queries::lang_refs::is_language_file;
use rayon::prelude::*;
use serde_json::Value;
use std::path::Path;

pub(super) fn runs_serially(request: &AnalyzeReportRequest) -> bool {
    let language = |file: &Value| {
        file.as_str()
            .is_some_and(|s| is_language_file(Path::new(s)))
    };
    match request.report_type.as_str() {
        // Each planner builds its own parallel graph. Finish one before starting
        // the next so their working sets do not overlap.
        "testsPlan" => true,
        "symbols" => request
            .options
            .get("files")
            .and_then(Value::as_array)
            .is_some_and(|files| files.iter().any(language)),
        "callSites" | "deadExports" => request.options.get("file").is_some_and(language),
        _ => false,
    }
}

pub(super) fn run_reports(
    requests: &[AnalyzeReportRequest],
    run: impl Fn(&AnalyzeReportRequest) -> Result<AnalyzeReportResult> + Sync,
) -> Vec<Result<AnalyzeReportResult>> {
    // A language fact OnceLock initializer runs parallel file extraction. If its
    // worker steals a sibling report waiting for that cell, it blocks itself.
    // Keep those consumers in one task while independent reports run in parallel.
    let (serial, independent): (Vec<_>, Vec<_>) = requests
        .iter()
        .enumerate()
        .partition(|(_, request)| runs_serially(request));
    let execute = |(index, request)| (index, run(request));
    let (mut results, parallel) = rayon::join(
        || serial.into_iter().map(execute).collect::<Vec<_>>(),
        || independent.into_par_iter().map(execute).collect::<Vec<_>>(),
    );
    results.extend(parallel);
    // Preserve both output order and the first error in request order.
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests;
