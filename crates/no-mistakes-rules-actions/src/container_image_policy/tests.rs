pub(super) use super::dockerfile::test_support::scan_dockerfile_source;
pub(super) use super::dockerfile_expand::{eval_var_expr, ArgScope, ArgValue};
pub(super) use super::dockerfile_param::expand_param_value;
pub(super) use super::options::{compile, validate_rule, Options};
pub(super) use super::policy::{evaluate_image, registry_allowed};
pub(super) use super::*;
use std::sync::Arc;

pub(super) use no_mistakes_rule_kernel::{config::rules::RuleDef, file_diagnostics::Unanalyzable};

pub(super) const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub(super) fn rule_def(options: serde_json::Value) -> RuleDef {
    serde_json::from_value(serde_json::json!({
        "rule": RULE_ID,
        "scope": "repository",
        "options": options
    }))
    .unwrap()
}

pub(super) fn compiled(registries: &[&str], require_digest: bool) -> options::CompiledOptions {
    compile(Options {
        allowed_registries: registries.iter().map(|s| (*s).to_owned()).collect(),
        require_digest,
        allowed_expressions: vec!["${{ matrix.approved }}".to_owned()],
        dockerfile_globs: vec!["**/Dockerfile".to_owned(), "**/Dockerfile.*".to_owned()],
        exclude_paths: Vec::new(),
    })
    .unwrap()
}

#[test]
fn options_validation_accepts_valid_and_rejects_invalid_inputs() {
    assert!(validate_rule(&rule_def(serde_json::json!({
        "allowedRegistries": ["ghcr.io/acme/"],
        "requireDigest": true,
        "allowedExpressions": ["${{ matrix.image }}"],
        "dockerfileGlobs": ["**/Dockerfile", "docker/*.Dockerfile"],
        "excludePaths": ["docker/legacy/**"]
    })))
    .is_ok());
    assert!(validate_rule(&rule_def(serde_json::json!({
        "allowedRegistries": ["ghcr.io"],
        "dockerfileGlobs": []
    })))
    .is_ok());

    for invalid in [
        serde_json::json!({}),
        serde_json::json!({ "allowedRegistries": [] }),
        serde_json::json!({ "allowedRegistries": ["  "] }),
        serde_json::json!({ "allowedRegistries": ["https://ghcr.io"] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "allowedExpressions": [" "] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "dockerfileGlobs": [" "] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "dockerfileGlobs": ["[bad"] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "excludePaths": ["[bad"] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "unknownField": true }),
    ] {
        assert!(
            validate_rule(&rule_def(invalid.clone())).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn policy_registry_prefix_boundaries_and_digest_pinning() {
    assert!(registry_allowed("ghcr.io/org/app:1", &["ghcr.io".into()]));
    assert!(registry_allowed("GHCR.IO/org/app:1", &["ghcr.io".into()]));
    assert!(!registry_allowed(
        "ghcr.io.evil.com/org/app:1",
        &["ghcr.io".into()]
    ));
    assert!(!registry_allowed("ghcr.io:latest", &["ghcr.io".into()]));

    let path_allow = vec!["ghcr.io/acme".to_owned()];
    assert!(registry_allowed("ghcr.io/acme/api:1", &path_allow));
    assert!(registry_allowed("ghcr.io/acme:1", &path_allow));
    assert!(registry_allowed(
        &format!("ghcr.io/acme@sha256:{DIGEST}"),
        &path_allow
    ));
    assert!(!registry_allowed("ghcr.io/acme-evil/api:1", &path_allow));

    let slash_allow = vec!["ghcr.io/acme/".to_owned()];
    assert!(registry_allowed("ghcr.io/acme/api:1", &slash_allow));
    assert!(!registry_allowed("ghcr.io/acme-evil/api:1", &slash_allow));

    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    evaluate_image(
        "f",
        1,
        "`FROM`",
        "   ",
        &opts,
        &mut diag,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Advise, None, None),
    );
    assert_eq!(diag.advisories.len(), 1);
    evaluate_image(
        "f",
        2,
        "`container`",
        "${{ matrix.approved }}",
        &opts,
        &mut diag,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Report, None, None),
    );
    let no_digest_opts = compiled(&["ghcr.io/acme/"], false);
    evaluate_image(
        "f",
        3,
        "`FROM`",
        "ghcr.io/acme/api:1",
        &no_digest_opts,
        &mut diag,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Report, None, None),
    );
    assert!(diag.findings.is_empty());
}

impl ContainerHost for crate::rules::tests::TestActionsHost<'_> {
    fn dockerfile_document(&self, _path: &Path, source: Arc<str>) -> Arc<DockerfileDocument> {
        Arc::new(DockerfileDocument::parse(source))
    }
}
