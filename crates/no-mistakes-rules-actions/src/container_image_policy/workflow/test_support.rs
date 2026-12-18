use super::*;
pub(in crate::container_image_policy) fn scan_document(
    document: &crate::yaml_document::Document,
    start_root: usize,
    rel: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
    suppression_index: Option<&dyn SuppressionIndex>,
) -> bool {
    let scan_opts = ScanOptions {
        rel,
        policy,
        compiled: opts,
        suppression: suppression_index,
        custom_message: None,
        usage: None,
    };
    scan_document_with_custom_message(document, start_root, &scan_opts, diagnostics)
}

pub(in crate::container_image_policy) fn scan_workflow_file(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &impl ContainerHost,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    scan_workflow_file_with_custom_message(
        root,
        path,
        rel,
        sources,
        opts,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(policy, None, None),
    )
    .0
}
