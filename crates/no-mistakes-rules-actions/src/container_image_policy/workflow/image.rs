use super::super::options::CompiledOptions;
use super::super::policy::{evaluate_image, finding};
use crate::yaml_images::{
    YamlImageRef, BUILDKIT_DEFAULT_IMAGE, BUILDX_APPEND, BUILDX_APPEND_DEFAULT,
    BUILDX_APPEND_DRIVER, BUILDX_DEFAULT, BUILDX_DRIVER, BUILDX_OPTS, BUILDX_ROOTLESS,
};
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

/// Judge one image that a workflow or action names.
pub(super) fn evaluate_workflow_image(
    rel: &str,
    item: &YamlImageRef<'_>,
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
    audit: AuditContext<'_>,
) {
    let context = match item.key {
        BUILDX_DEFAULT => {
            "`docker/setup-buildx-action` default BuildKit (no `image=` in `driver-opts`)"
                .to_owned()
        }
        BUILDX_APPEND_DEFAULT => {
            "`docker/setup-buildx-action` default BuildKit (appended node without `image=`)"
                .to_owned()
        }
        key => format!("`{key}`"),
    };
    let detail = match item.image {
        // An exactly allowed expression is left to `evaluate_image`, which
        // records that the entry is used.
        Some(driver)
            if [BUILDX_DRIVER, BUILDX_APPEND_DRIVER].contains(&item.key)
                && !opts.allowed_expressions.iter().any(|entry| entry == driver) =>
        {
            let place = if item.key == BUILDX_DRIVER {
                "in `driver-opts`"
            } else {
                "in the `driver-opts` of the appended node"
            };
            format!(
                "`driver` of `docker/setup-buildx-action` is `{driver}`, outside `allowedExpressions`; cannot verify whether the default BuildKit image `{BUILDKIT_DEFAULT_IMAGE}` is pulled; name the image with `image=` {place}."
            )
        }
        Some(value) if item.key == BUILDX_ROOTLESS => {
            if opts.allowed_expressions.iter().any(|entry| entry == value) {
                if let Some(usage) = audit.usage {
                    usage.suppress(opts.allowed_expressions.iter().map(|entry| entry == value));
                }
                return;
            }
            let reason = if value.contains("${{") {
                format!("is `{value}`, outside `allowedExpressions`")
            } else {
                format!("is `{value}`, which buildx cannot parse as a boolean")
            };
            format!(
                "`rootless` in `driver-opts` of `docker/setup-buildx-action` {reason}; cannot verify whether the default BuildKit image is `{BUILDKIT_DEFAULT_IMAGE}` or its `-rootless` form; write a boolean literal or name the image with `image=`."
            )
        }
        Some(image) => {
            evaluate_image(rel, item.line, &context, image, opts, diagnostics, audit);
            return;
        }
        None if item.key == BUILDX_OPTS || item.key == BUILDX_APPEND => format!(
            "{context} of `docker/setup-buildx-action` cannot be read; cannot verify the BuildKit image."
        ),
        None => format!(
            "{context} image has an unsupported YAML value; quote the image name so this check can verify it."
        ),
    };
    diagnostics.unanalyzable(
        audit.unanalyzable,
        finding(rel, item.line, "unanalyzable", detail),
    );
}
