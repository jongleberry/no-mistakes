use crate::registration::quality::path_layout::file_extension_policy::check_with_files_and_sources;
use crate::{check_runner, codebase, config};
use codebase::rules::{file_extension_policy, source_store_for_files, RuleFinding};
use config::v2::schema::{RuleDef, RuleScope, RuleSeverity};
use config::v2::{DisableDirectivePolicy, NoMistakesConfig};
use std::path::{Path, PathBuf};

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    check_with_files_and_sources(root, config, files, &sources)
}

#[test]
fn stale_allowances_require_checked_files_and_raw_findings() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/unused-allow-other"),
    );
    let config = config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    let findings = check_with_files(&root, &config, &[]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn allow_entries_cannot_hide_scope_configuration_errors() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/unused-allow-other"),
    );
    let mut config = config::v2::load_v2_config(&root, None).unwrap();
    config.rules[0].options = serde_yaml::from_str(
        "scopes: [{path: '../../: file uses ', bannedExtensions: [.js]}]\nallowlist: [.no-mistakes.yml]",
    )
    .unwrap();
    let findings = check_with_files(&root, &config, &[root.join(".no-mistakes.yml")]).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, file_extension_policy::RULE_ID);
    assert!(findings[0].message.contains("configured root escapes"));
}

#[test]
fn programmatic_multi_application_unused_allow_policies_route_independently() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check/unused-allow-rule-override/fixture"),
    );
    let app = |allow: &str, policy: Option<DisableDirectivePolicy>, severity| {
        RuleDef {
        rule: file_extension_policy::RULE_ID.into(),
        scope: Some(RuleScope::Repository),
        severity,
        report_unused_allow_entries: policy,
        options: serde_yaml::from_str(&format!(
            "scopes: [{{path: src, bannedExtensions: [.jsx]}}]\nallowlist: [{allow}, src/advisory-violation.jsx]"
        ))
        .unwrap(),
        ..Default::default()
    }
    };
    let config = NoMistakesConfig {
        report_unused_allow_entries: DisableDirectivePolicy::Advise,
        rules: vec![
            app(
                "src/a.js",
                Some(DisableDirectivePolicy::Report),
                RuleSeverity::Advisory,
            ),
            app("src/b.js", None, RuleSeverity::Error),
            app(
                "src/c.js",
                Some(DisableDirectivePolicy::Ignore),
                RuleSeverity::Error,
            ),
        ],
        ..Default::default()
    };
    let mut rules = file_extension_policy::check(&root, &config).unwrap();
    let mut queues = Vec::new();
    let mut codebase = Vec::new();
    let mut advisories = Vec::new();
    check_runner::results::advisories::demote(
        &config,
        &mut queues,
        &mut rules,
        &mut codebase,
        &mut advisories,
    );
    assert_eq!(rules.len(), 1, "rules={rules:?} advisories={advisories:?}");
    assert_eq!(rules[0].rule, "unused-allow-entry");
    assert_eq!(rules[0].line, 1);
    assert_eq!(rules[0].target.as_deref(), Some("src/a.js"));
    assert_eq!(
        advisories.len(),
        1,
        "rules={rules:?} advisories={advisories:?}"
    );
    assert_eq!(advisories[0].rule, "unused-allow-entry");
    assert_eq!(advisories[0].line, 1);
    assert_eq!(advisories[0].target.as_deref(), Some("src/b.js"));
    assert_eq!(config, config.clone());
}

#[test]
fn unrecorded_unused_allow_policy_falls_back_to_repo_default_only() {
    let synthetic = |import: Option<&str>| RuleFinding {
        rule: "unused-allow-entry".into(),
        file: ".no-mistakes.yml".into(),
        line: 1,
        message: "stale".into(),
        import: import.map(str::to_string),
        target: Some("src/a.js".into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let app = |policy| {
        RuleDef {
        rule: file_extension_policy::RULE_ID.into(),
        scope: Some(RuleScope::Repository),
        report_unused_allow_entries: Some(policy),
        options: serde_yaml::from_str(
            "scopes: [{path: src, bannedExtensions: [.jsx]}]\nallowlist: [src/a.js, src/advisory-violation.jsx]",
        )
        .unwrap(),
        ..Default::default()
    }
    };

    for repo_default in [
        DisableDirectivePolicy::Advise,
        DisableDirectivePolicy::Ignore,
        DisableDirectivePolicy::Report,
    ] {
        let mut config = NoMistakesConfig {
            report_unused_allow_entries: repo_default,
            ..Default::default()
        };
        assert_eq!(
            config.unused_allow_policy_for(&synthetic(None)),
            repo_default
        );
        assert_eq!(
            config.unused_allow_policy_for(&synthetic(Some(file_extension_policy::RULE_ID))),
            repo_default
        );

        for sibling_policy in [
            DisableDirectivePolicy::Ignore,
            DisableDirectivePolicy::Advise,
            DisableDirectivePolicy::Report,
        ] {
            config.rules.push(app(sibling_policy));
            assert_eq!(
                config.unused_allow_policy_for(&synthetic(Some(file_extension_policy::RULE_ID))),
                repo_default
            );
        }
    }

    let unrecorded_config = NoMistakesConfig {
        report_unused_allow_entries: DisableDirectivePolicy::Advise,
        rules: vec![app(DisableDirectivePolicy::Report)],
        ..Default::default()
    };
    let mut rules = vec![synthetic(Some(file_extension_policy::RULE_ID))];
    let mut queues = Vec::new();
    let mut codebase = Vec::new();
    let mut advisories = Vec::new();
    check_runner::results::advisories::demote(
        &unrecorded_config,
        &mut queues,
        &mut rules,
        &mut codebase,
        &mut advisories,
    );
    assert!(
        rules.is_empty(),
        "rules={rules:?} advisories={advisories:?}"
    );
    assert_eq!(advisories.len(), 1, "advisories={advisories:?}");

    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check/unused-allow-rule-override/fixture"),
    );
    for order in [
        vec![
            app(DisableDirectivePolicy::Ignore),
            app(DisableDirectivePolicy::Advise),
            app(DisableDirectivePolicy::Report),
        ],
        vec![
            app(DisableDirectivePolicy::Report),
            app(DisableDirectivePolicy::Advise),
        ],
    ] {
        let config = NoMistakesConfig {
            report_unused_allow_entries: DisableDirectivePolicy::Advise,
            rules: order,
            ..Default::default()
        };
        let mut rules = file_extension_policy::check(&root, &config).unwrap();
        let mut queues = Vec::new();
        let mut codebase = Vec::new();
        let mut advisories = Vec::new();
        check_runner::results::advisories::demote(
            &config,
            &mut queues,
            &mut rules,
            &mut codebase,
            &mut advisories,
        );
        assert_eq!(rules.len(), 1, "rules={rules:?} advisories={advisories:?}");
        assert!(advisories.is_empty(), "advisories={advisories:?}");
    }
}

#[test]
fn standalone_check_reports_deleted_allowlisted_file() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check/unused-allow-rule-override/fixture"),
    );
    let config = NoMistakesConfig {
        report_unused_allow_entries: DisableDirectivePolicy::Report,
        rules: vec![RuleDef {
            rule: file_extension_policy::RULE_ID.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(
                "scopes: [{path: src, bannedExtensions: [.jsx]}]\nallowlist: [src/deleted.jsx, src/advisory-violation.jsx]",
            )
            .unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    };

    let findings = file_extension_policy::check(&root, &config).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    assert_eq!(findings[0].target.as_deref(), Some("src/deleted.jsx"));
}
