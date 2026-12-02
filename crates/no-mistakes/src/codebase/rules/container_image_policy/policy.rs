use super::options::CompiledOptions;
use super::RULE_ID;
use crate::codebase::rules::github_actions_workflow_files::yaml_images::is_sha256_pinned;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};

pub(super) fn finding(rel: &str, line: usize, target: &str, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: rel.to_owned(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some(target.to_owned()),
    }
}

pub(super) fn normalize_host_case(reference: &str) -> String {
    match reference.split_once('/') {
        Some((host, rest)) => format!("{}/{}", host.to_ascii_lowercase(), rest),
        None => reference.to_ascii_lowercase(),
    }
}

pub(super) fn registry_allowed(image: &str, allowed_registries: &[String]) -> bool {
    let normalized_image = normalize_host_case(image);
    allowed_registries.iter().any(|raw_prefix| {
        let prefix = normalize_host_case(raw_prefix);
        if prefix.ends_with('/') {
            normalized_image.starts_with(&prefix)
        } else if prefix.contains('/') {
            normalized_image.strip_prefix(&prefix).is_some_and(|rest| {
                rest.is_empty()
                    || rest.starts_with('/')
                    || rest.starts_with(':')
                    || rest.starts_with('@')
            })
        } else {
            normalized_image
                .strip_prefix(&prefix)
                .is_some_and(|rest| rest.starts_with('/'))
        }
    })
}

pub(super) fn evaluate_image(
    rel: &str,
    line: usize,
    context: &str,
    image: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) -> usize {
    let image = image.trim();
    if image.is_empty() {
        let item = finding(
            rel,
            line,
            "unanalyzable",
            format!("{context} image reference is empty; cannot verify registry or digest."),
        );
        let bytes = item.message.len();
        diagnostics.unanalyzable(policy, item);
        return bytes;
    }
    if image.contains("${{") {
        if opts.allowed_expressions.contains(image) {
            return 0;
        }
        let item = finding(
            rel,
            line,
            "unanalyzable",
            format!(
                "{context} image `{image}` uses an expression outside `allowedExpressions`; cannot verify registry or digest."
            ),
        );
        let bytes = item.message.len();
        diagnostics.unanalyzable(policy, item);
        return bytes;
    }
    let mut emitted_bytes = 0;
    if !registry_allowed(image, &opts.allowed_registries) {
        let allowed = opts.allowed_registries.join(", ");
        let item = finding(
            rel,
            line,
            image,
            format!(
                "{context} image `{image}` is not from an allowed registry (allowed: {allowed}); use an image from an allowed registry."
            ),
        );
        emitted_bytes += item.message.len();
        diagnostics.findings.push(item);
    }
    if opts.require_digest && !is_sha256_pinned(image) {
        let item = finding(
            rel,
            line,
            image,
            format!(
                "{context} image `{image}` must be pinned with `@sha256:<64-hex-digest>`; resolve and pin the image digest."
            ),
        );
        emitted_bytes += item.message.len();
        diagnostics.findings.push(item);
    }
    emitted_bytes
}
