use super::options::CompiledOptions;
use super::RULE_ID;
use crate::yaml_images::is_sha256_pinned;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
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
        uncovered_lines: Vec::new(),
    }
}

pub(super) fn normalize_host_case(reference: &str) -> String {
    match reference.split_once('/') {
        Some((host, rest)) => {
            let lower = host.to_ascii_lowercase();
            let host = if lower == "index.docker.io" {
                "docker.io"
            } else {
                lower.as_str()
            };
            format!("{host}/{rest}")
        }
        None => {
            let lower = reference.to_ascii_lowercase();
            if lower == "index.docker.io" {
                "docker.io".to_owned()
            } else {
                lower
            }
        }
    }
}

pub(super) fn canonicalize_image(image: &str) -> String {
    match image.split_once('/') {
        Some((first, rest))
            if first.contains('.')
                || first.contains(':')
                || first.eq_ignore_ascii_case("localhost")
                || first.bytes().any(|b| b.is_ascii_uppercase()) =>
        {
            let host = normalize_host_case(first);
            if host == "docker.io" && !rest.contains('/') {
                format!("docker.io/library/{rest}")
            } else {
                format!("{host}/{rest}")
            }
        }
        Some((org, rest)) => format!("docker.io/{org}/{rest}"),
        None => format!("docker.io/library/{image}"),
    }
}

pub(super) fn registry_allowed(image: &str, allowed_registries: &[String]) -> bool {
    let normalized_image = canonicalize_image(image);
    allowed_registries.iter().any(|raw_prefix| {
        let prefix = normalize_host_case(raw_prefix);
        if prefix.ends_with('/') {
            normalized_image.starts_with(&prefix)
        } else if prefix.contains('/') {
            matches_repository_prefix(&normalized_image, &prefix)
                || prefix.strip_prefix("docker.io/").is_some_and(|name| {
                    !name.contains('/')
                        && matches_repository_prefix(
                            &normalized_image,
                            &format!("docker.io/library/{name}"),
                        )
                })
        } else {
            normalized_image
                .strip_prefix(&prefix)
                .is_some_and(|rest| rest.starts_with('/'))
        }
    })
}

fn matches_repository_prefix(image: &str, prefix: &str) -> bool {
    image
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', ':', '@']))
}

pub(super) fn allow_expression(
    image: &str,
    opts: &CompiledOptions,
    audit: AuditContext<'_>,
) -> bool {
    if !image.contains("${{") || !opts.allowed_expressions.iter().any(|entry| entry == image) {
        return false;
    }
    if let Some(usage) = audit.usage {
        usage.suppress(opts.allowed_expressions.iter().map(|entry| entry == image));
    }
    true
}

pub(super) fn evaluate_image(
    rel: &str,
    line: usize,
    context: &str,
    image: &str,
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
    audit: AuditContext<'_>,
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
        diagnostics.unanalyzable(audit.unanalyzable, item);
        return bytes;
    }
    if image.contains("${{") {
        if allow_expression(image, opts, audit) {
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
        diagnostics.unanalyzable(audit.unanalyzable, item);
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

pub(super) fn diagnostic_bytes(findings: &[RuleFinding]) -> usize {
    findings
        .iter()
        .map(|finding| {
            std::mem::size_of::<RuleFinding>()
                + finding.file.len()
                + finding.rule.len()
                + finding.message.len()
                + finding.target.as_ref().map_or(0, String::len)
        })
        .sum()
}

pub(super) fn diagnostic_bytes_with_custom_message(
    findings: &[RuleFinding],
    custom_message: Option<&str>,
) -> usize {
    let bytes = diagnostic_bytes(findings);
    let Some(custom_message) = custom_message else {
        return bytes;
    };
    bytes.saturating_add(findings.len().saturating_mul(custom_message.len() + 2))
}
