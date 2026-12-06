use super::RULE_ID;
use super::options::CompiledOptions;
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, suppression::SuppressionIndex};
use std::path::Path;

mod scan;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) use scan::scan_document;
use scan::scan_document_with_custom_message;

struct ScanOptions<'a> {
    rel: &'a str,
    policy: Unanalyzable,
    compiled: &'a CompiledOptions,
    suppression: Option<&'a dyn SuppressionIndex>,
    custom_message: Option<&'a str>,
}

pub(super) const YAML_IMAGE_FINDING_BUDGET_MESSAGE: &str = "YAML image findings exceeded their byte budget; simplify the registry allowlist or repeated image references.";
pub(super) const YAML_IMAGE_ADVISORY_BUDGET_MESSAGE: &str =
    "YAML image advisories exceeded their byte budget; subsequent image checks continued.";
pub(super) const YAML_IMAGE_TRAVERSAL_BUDGET_MESSAGE: &str = "YAML image traversal exceeded its budget; simplify nested aliases so this check can verify the file.";

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn scan_workflow_file(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    scan_workflow_file_with_custom_message(root, path, rel, sources, opts, policy, None)
}

pub(super) fn scan_workflow_file_with_custom_message(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    custom_message: Option<&str>,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let content = match source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(err_finding) => {
            diagnostics.unanalyzable(policy, *err_finding);
            return diagnostics;
        }
    };
    let positional = sources.positional_yaml(path, &content);
    let suppression = sources.suppressions_for_path(path);
    let scan_opts = ScanOptions {
        rel,
        policy,
        compiled: opts,
        suppression: suppression.as_ref().map(|index| index as &dyn SuppressionIndex),
        custom_message,
    };
    scan_document_with_custom_message(&positional.document, 0, &scan_opts, &mut diagnostics);
    if positional.incomplete_line.is_some() {
        if let Some(recovery) = &positional.recovery {
            scan_document_with_custom_message(
                recovery,
                positional.document.roots().len(),
                &scan_opts,
                &mut diagnostics,
            );
        }
        diagnostics.unanalyzable(
            policy,
            source_access::unanalyzable_source(
                root,
                path,
                RULE_ID,
                "cannot parse YAML with comment locations",
            ),
        );
    }
    diagnostics
}
