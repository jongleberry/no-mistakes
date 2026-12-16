use super::super::policy::evaluate_image;
use super::{finding, AnalysisDiagnostics, CompiledOptions, Unanalyzable};
use crate::container_image_policy::dockerfile_document::DockerfileDocument;

pub(super) fn check_directives(
    rel: &str,
    document: &DockerfileDocument,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if let Some((line, image)) = &document.frontend {
        evaluate_image(
            rel,
            *line,
            "`syntax` frontend",
            image,
            opts,
            policy,
            diagnostics,
        );
        diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                *line,
                "unanalyzable",
                "Dockerfile selects an external frontend; its interpretation cannot be verified by the bundled parser.".to_owned(),
            ),
        );
    }
    if let Some(line) = document.unsupported_escape_line {
        diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                line,
                "unanalyzable",
                "Dockerfile uses an unsupported escape directive; use the default backslash escape to verify image references.".to_owned(),
            ),
        );
    }
}
