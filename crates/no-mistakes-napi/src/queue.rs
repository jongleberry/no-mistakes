use super::options::{project_roots, to_napi_error};
use super::project::project_setup;
use crate::option_fields::SharedOptionsFunction;
use anyhow::bail;
use no_mistakes::cli::root_scoped_edge_depth;
use no_mistakes::queue::{
    analyze_project_indexed_with_config, analyze_project_with_config, CheckReport, RelatedDirection,
};
use std::path::Path;

pub(crate) fn parse_queue_direction(value: Option<&str>) -> anyhow::Result<RelatedDirection> {
    match value.unwrap_or("both") {
        "deps" => Ok(RelatedDirection::Deps),
        "dependents" => Ok(RelatedDirection::Dependents),
        "both" => Ok(RelatedDirection::Both),
        value => bail!("unknown direction: {value}"),
    }
}

pub(crate) fn queues_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(SharedOptionsFunction::Queues, options)?;
    let config = options.config.as_deref().map(Path::new);
    let report = analyze_project_with_config(&root, tsconfig.as_deref(), config, &options.filters)
        .map_err(to_napi_error)?;
    Ok(no_mistakes::cli::json_string(&report))
}

pub(crate) fn queue_edges_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(SharedOptionsFunction::QueueEdges, options)?;
    let config = options.config.as_deref().map(Path::new);
    let report =
        analyze_project_indexed_with_config(&root, tsconfig.as_deref(), config, &options.filters)
            .map_err(to_napi_error)?;
    let files = project_roots(&options);
    warn_unread(report.report());
    let spellings = report.resolve_roots(&root, &files).map_err(to_napi_error)?;
    let depth = root_scoped_edge_depth(&files, options.depth);
    let edges = report.edge_view(&spellings, depth);
    Ok(no_mistakes::cli::json_string(&edges))
}

pub(crate) fn queue_related_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(SharedOptionsFunction::QueueRelated, options)?;
    let files = project_roots(&options);
    if files.is_empty() {
        return Err(napi::Error::from_reason(
            "files must contain at least one file".to_string(),
        ));
    }
    let config = options.config.as_deref().map(Path::new);
    let report =
        analyze_project_indexed_with_config(&root, tsconfig.as_deref(), config, &options.filters)
            .map_err(to_napi_error)?;
    warn_unread(report.report());
    let spellings = report.resolve_roots(&root, &files).map_err(to_napi_error)?;
    let direction = parse_queue_direction(options.direction.as_deref()).map_err(to_napi_error)?;
    let edges = report.related(&spellings, direction);
    Ok(no_mistakes::cli::json_string(&edges))
}

pub(crate) fn queue_check_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let (options, root, tsconfig) = project_setup(SharedOptionsFunction::QueueCheck, options)?;
    let config = options.config.as_deref().map(Path::new);
    let report = analyze_project_with_config(&root, tsconfig.as_deref(), config, &options.filters)
        .map_err(to_napi_error)?;
    if check_diagnostics(&report, options.include_diagnostics) {
        Ok(no_mistakes::cli::json_string(&CheckReport {
            findings: &report.check,
            diagnostics: &report.diagnostics,
        }))
    } else {
        warn_unread(&report);
        Ok(no_mistakes::cli::json_string(&report.check))
    }
}

pub(crate) fn check_diagnostics(
    report: &no_mistakes::queue::ProjectReport,
    requested: bool,
) -> bool {
    requested
        || report.diagnostics.iter().any(|d| {
            matches!(
                d.kind,
                no_mistakes::queue::DiagnosticKind::MessengerGap
                    | no_mistakes::queue::DiagnosticKind::KafkaGap
            )
        })
}

pub(crate) fn warn_unread(report: &no_mistakes::queue::ProjectReport) {
    use no_mistakes::queue::{format_diagnostic, DiagnosticKind};
    for diagnostic in &report.diagnostics {
        if diagnostic.kind == DiagnosticKind::UnreadSource {
            no_mistakes::diagnostics::print_stderr(format_args!(
                "{}",
                format_diagnostic(diagnostic)
            ));
        }
    }
}

#[cfg(test)]
mod tests;
