use super::{native_uncertain, NativeContext};
use no_mistakes_core::codebase::dotnet::DotnetProjectFacts;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Reports each broken import once, and says whether the project has any.
pub(super) fn report_import_errors(
    ctx: &NativeContext<'_>,
    project: &DotnetProjectFacts,
    seen: &mut BTreeSet<PathBuf>,
    diagnostics: &mut AnalysisDiagnostics,
) -> bool {
    for (import, error) in &project.import_xml_errors {
        if seen.insert(import.clone()) {
            let label = relative_slash_path(ctx.root, import);
            let message = format!("failed to parse imported MSBuild file `{label}`: {error}");
            diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, import, 1, &message));
        }
    }
    !project.import_xml_errors.is_empty()
}
