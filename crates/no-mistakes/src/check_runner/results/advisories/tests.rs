use super::collect;
use no_mistakes::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;
use std::sync::Arc;

fn redirect_config(options: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: no_mistakes::codebase::rules::NEXTJS_REDIRECT_DESTINATIONS.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(options).unwrap(),
        ..Default::default()
    });
    config
}

#[test]
fn final_advisory_collection_does_not_rescan_nextjs_configs() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/nextjs-redirect-destinations/fixture/dest-non-string"),
    );
    let files = no_mistakes::codebase::ts_source::walk_files(&root, &[]);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let mut config = redirect_config("{ effort: low, unanalyzable: advise }");
    no_mistakes::codebase::rules::analysis_policy::prepare_rule_analysis(
        &root,
        &mut config,
        &files,
        &sources,
    )
    .unwrap();
    let ordinary = collect(true, false, &root, &config, &files, &sources).unwrap();
    let deferred = collect(true, true, &root, &config, &files, &sources).unwrap();
    assert!(ordinary.is_empty(), "{ordinary:?}");
    assert_eq!(deferred, ordinary);
}

#[test]
fn advisory_option_errors_survive_both_suppression_modes() {
    let root = Path::new("/repo");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: no_mistakes::codebase::rules::AGENTS_MD_MAX_SIZE.into(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{ maxLines: invalid }").unwrap(),
        ..Default::default()
    });
    for include_suppressed in [false, true] {
        assert!(
            collect(false, include_suppressed, root, &config, &[], &sources)
                .unwrap()
                .is_empty()
        );
        let error = collect(true, include_suppressed, root, &config, &[], &sources).unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("agents-md-max-size"), "{message}");
        assert!(message.contains("options.maxLines"), "{message}");
    }
}

#[test]
fn programmatic_multi_application_unused_allow_policies_route_independently() {
    use no_mistakes::codebase::rules::file_extension_policy;
    use no_mistakes::config::v2::DisableDirectivePolicy;

    let root = no_mistakes::codebase::ts_resolver::normalize_path(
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
        report_unused_allow_entries: Some(DisableDirectivePolicy::Advise),
        rules: vec![
            app(
                "src/a.js",
                Some(DisableDirectivePolicy::Report),
                no_mistakes::config::v2::schema::RuleSeverity::Advisory,
            ),
            app(
                "src/b.js",
                None,
                no_mistakes::config::v2::schema::RuleSeverity::Error,
            ),
            app(
                "src/c.js",
                Some(DisableDirectivePolicy::Ignore),
                no_mistakes::config::v2::schema::RuleSeverity::Error,
            ),
        ],
        ..Default::default()
    };
    let mut rules = file_extension_policy::check(&root, &config).unwrap();
    let mut queues = Vec::new();
    let mut codebase = Vec::new();
    let mut advisories = Vec::new();
    super::demote(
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
    use no_mistakes::codebase::rules::{file_extension_policy, RuleFinding};
    use no_mistakes::config::v2::DisableDirectivePolicy;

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
            report_unused_allow_entries: Some(repo_default),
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
        report_unused_allow_entries: Some(DisableDirectivePolicy::Advise),
        rules: vec![app(DisableDirectivePolicy::Report)],
        ..Default::default()
    };
    let mut rules = vec![synthetic(Some(file_extension_policy::RULE_ID))];
    let mut queues = Vec::new();
    let mut codebase = Vec::new();
    let mut advisories = Vec::new();
    super::demote(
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

    // Duplicate finding key across advise + report applications promotes to report.
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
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
            report_unused_allow_entries: Some(DisableDirectivePolicy::Advise),
            rules: order,
            ..Default::default()
        };
        let mut rules = file_extension_policy::check(&root, &config).unwrap();
        let mut queues = Vec::new();
        let mut codebase = Vec::new();
        let mut advisories = Vec::new();
        super::demote(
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
