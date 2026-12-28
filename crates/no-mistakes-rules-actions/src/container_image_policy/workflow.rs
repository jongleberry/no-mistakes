use super::options::CompiledOptions;
use super::ContainerHost;
use super::RULE_ID;
use no_mistakes_rule_kernel::allow_usage::{AllowUsage, AuditContext};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::source_access;
use no_mistakes_rule_kernel::{
    file_diagnostics::AnalysisDiagnostics, suppression::SuppressionIndex,
};
use std::path::Path;

mod image;
mod run;
mod scan;

use scan::scan_document_with_custom_message;

struct ScanOptions<'a> {
    rel: &'a str,
    policy: Unanalyzable,
    compiled: &'a CompiledOptions,
    suppression: Option<&'a dyn SuppressionIndex>,
    custom_message: Option<&'a str>,
    usage: Option<&'a AllowUsage>,
}

pub(super) const YAML_IMAGE_FINDING_BUDGET_MESSAGE: &str = "YAML image findings exceeded their byte budget; simplify the registry allowlist or repeated image references.";
pub(super) const YAML_IMAGE_ADVISORY_BUDGET_MESSAGE: &str =
    "YAML image advisories exceeded their byte budget; subsequent image checks continued.";
pub(super) const YAML_IMAGE_TRAVERSAL_BUDGET_MESSAGE: &str = "YAML image traversal exceeded its budget; simplify nested aliases so this check can verify the file.";

pub(super) fn scan_workflow_file_with_custom_message(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &impl ContainerHost,
    opts: &CompiledOptions,
    audit: AuditContext<'_>,
) -> (AnalysisDiagnostics, bool) {
    let mut diagnostics = AnalysisDiagnostics::default();
    let content = match source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(err_finding) => {
            diagnostics.unanalyzable(audit.unanalyzable, *err_finding);
            return (diagnostics, false);
        }
    };
    let positional = sources.positional_yaml(path, &content);
    let suppression = sources.suppression_index_for_path(path);
    let scan_opts = ScanOptions {
        rel,
        policy: audit.unanalyzable,
        compiled: opts,
        suppression: suppression
            .as_ref()
            .map(|index| index as &dyn SuppressionIndex),
        custom_message: audit.message,
        usage: audit.usage,
    };
    let action = crate::rules::workflow_files::gha_kind(rel).unwrap_or(false);
    let mut scanned =
        scan_document_with_custom_message(&positional.document, 0, &scan_opts, &mut diagnostics);
    scanned &= run::scan_document_runs(
        run::ScanInput {
            document: &positional.document,
            source: &content,
            rel,
            opts,
            audit,
        },
        0,
        action,
        &mut diagnostics,
    );
    if positional.incomplete_line.is_some() {
        if let Some(recovery) = &positional.recovery {
            let start_root = positional.document.roots().len();
            scanned &= scan_document_with_custom_message(
                recovery,
                start_root,
                &scan_opts,
                &mut diagnostics,
            );
            scanned &= run::scan_document_runs(
                run::ScanInput {
                    document: recovery,
                    source: &content,
                    rel,
                    opts,
                    audit,
                },
                start_root,
                action,
                &mut diagnostics,
            );
        }
        diagnostics.unanalyzable(
            audit.unanalyzable,
            source_access::unanalyzable_source(
                root,
                path,
                RULE_ID,
                "cannot parse YAML with comment locations",
            ),
        );
    }
    let complete = positional.incomplete_line.is_none() && scanned;
    (diagnostics, complete)
}

#[cfg(test)]
pub(super) mod test_support;
