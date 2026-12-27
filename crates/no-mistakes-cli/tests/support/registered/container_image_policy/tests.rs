use super::*;
use crate::codebase::ts_source::FileInventory;
#[test]
fn fixture_and_workflow_checks_cover_advise_custom_message_and_channels() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let config_dir = crate::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs");
    let mut default_cfg: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_dir.join("default.yml")).unwrap())
            .unwrap();
    let findings = check(&root, &default_cfg).unwrap();
    assert!(
        !findings.is_empty()
            && findings
                .iter()
                .all(|f| !f.file.contains("excluded") && !f.file.contains("file-disabled")),
        "excluded and file-disabled files must not report: {:?}",
        findings
    );
    default_cfg.rules[0].message = Some("custom image policy error".into());
    let custom = check(&root, &default_cfg).unwrap();
    assert!(
        !custom.is_empty()
            && custom
                .iter()
                .all(|f| f.message.starts_with("custom image policy error: "))
    );

    let advise_cfg: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_dir.join("advise.yml")).unwrap())
            .unwrap();
    let files = vec![
        root.join(".github/workflows/ci.yml"),
        root.join(".github/actions/release/action.yml"),
        root.join("Dockerfile"),
    ];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let diag =
        diagnostics_with_files_and_sources(&root, &advise_cfg, &files, &sources, false).unwrap();
    assert_eq!(
        diag.advisories.len(),
        2,
        "expected ci.yml expression + Dockerfile UNSET_TAG advisories: {:?}",
        diag.advisories
    );
    assert!(
        diag.findings
            .iter()
            .all(|f| f.target.as_deref() != Some("unanalyzable")),
        "advise mode should route unanalyzable items to advisories: {:?}",
        diag.findings
    );
}

#[test]
fn continued_from_suppression_uses_the_instruction_line() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .canonicalize()
        .unwrap();
    let config = serde_yaml::from_str(
        "rules:\n  - rule: container-image-policy\n    scope: repository\n    include: [Dockerfile.from-continued]\n    options: { allowedRegistries: [ghcr.io], requireDigest: false }\n",
    ).unwrap();
    let findings = super::check(&root, &config).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].line, 4);
    assert_eq!(
        findings[0].target.as_deref(),
        Some("external.example/second:1")
    );
}

#[test]
fn overlapping_rule_applications_share_the_dockerfile_parse() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .canonicalize()
        .unwrap();
    let files = [root.join("Dockerfile.from-continued")];
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(Arc::clone(&observer)),
    );
    let config = serde_yaml::from_str(concat!(
        "rules:\n  - rule: container-image-policy\n    scope: repository\n",
        "    options: { allowedRegistries: [external.example], requireDigest: false }\n",
        "  - rule: container-image-policy\n    scope: repository\n",
        "    options: { allowedRegistries: [ghcr.io], requireDigest: false }\n",
    ))
    .unwrap();
    let diagnostics =
        super::diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 2);
    assert_eq!(diagnostics.findings[1].line, 4);
    let work = observer.snapshot().work;
    assert_eq!(work["dockerfile.requests"], 2);
    assert_eq!(work["dockerfile.parses"], 1);
}

#[test]
fn rust_rule_entrypoint_rejects_invalid_application_options() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    for (fields, expected) in [
        ("    options: { unknown: true }", "unknown"),
        (
            "    options: { allowedRegistries: [] }",
            "allowedRegistries",
        ),
        (
            "    include: [\"[bad\"]\n    options: { allowedRegistries: [ghcr.io] }",
            "[bad",
        ),
        (
            "    options: { allowedRegistries: [ghcr.io], unanalyzable: unknown }",
            "unanalyzable",
        ),
    ] {
        let source = format!("rules:\n  - rule: {RULE_ID}\n    scope: repository\n{fields}\n");
        let config = serde_yaml::from_str(&source).unwrap();
        let error = check(&root, &config).unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
}

#[test]
fn no_mistakes_preset_matches_container_policy_dockerfile_globs() {
    let root = crate::test_support::rule_fixture_root("config-path-references")
        .join("cases/no-mistakes-dockerfile-glob-parity");
    let files = [
        ".no-mistakes.yml",
        "docker/Dockerfile.a",
        "docker/Dockerfile",
    ]
    .map(|path| root.join(path));
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap();

    let path_findings =
        crate::codebase::rules::config_path_references::check_with_files(&root, &config, &files)
            .unwrap();
    assert_eq!(path_findings.len(), 1, "{path_findings:?}");
    assert_eq!(path_findings[0].target.as_deref(), Some("docker"));

    let policy_findings =
        crate::codebase::rules::container_image_policy::check_with_files(&root, &config, &files)
            .unwrap();
    assert_eq!(policy_findings.len(), 1, "{policy_findings:?}");
    assert_eq!(policy_findings[0].file, "docker/Dockerfile.a");
}
