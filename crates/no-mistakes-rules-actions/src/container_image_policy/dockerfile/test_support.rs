use super::*;
pub(in crate::container_image_policy) fn scan_dockerfile(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &impl ContainerHost,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    scan_dockerfile_with_custom_message(
        root,
        path,
        rel,
        sources,
        opts,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(policy, None, None),
    )
    .0
}

pub(in crate::container_image_policy) fn scan_dockerfile_source(
    rel: &str,
    content: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let document = DockerfileDocument::parse(content.into());
    scan_document(
        rel,
        &document,
        opts,
        diagnostics,
        None,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(policy, None, None),
    );
}
