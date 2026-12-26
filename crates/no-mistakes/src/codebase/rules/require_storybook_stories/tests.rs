use super::*;
use crate::codebase::ts_resolver::{normalize_path, ImportResolver, TsConfig};
use crate::config::v2::schema::{Project, ProjectType, RuleDef};
use crate::react_traits::report::types::{ComponentFacts, ComponentRef, Environment};
use std::path::PathBuf;

pub(super) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/require-storybook-stories/fixture")
        .join(name)
}

pub(super) fn config(options: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "web".to_string(),
        Project {
            type_: Some(ProjectType::Nextjs),
            root: Some(".".to_string()),
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        projects: vec!["web".to_string()],
        options: serde_yaml::from_str(options).unwrap(),
        ..Default::default()
    });
    config
}

pub(super) fn empty_resolver(root: &std::path::Path) -> ImportResolver<'static> {
    let tsconfig = Box::leak(Box::new(TsConfig {
        dir: root.to_path_buf(),
        paths: vec![],
        paths_dir: root.to_path_buf(),
        base_url: None,
    }));
    ImportResolver::new(tsconfig)
}

/// One resolver for both kinds of lookup.
pub(super) fn same_resolver<'a>(resolver: &'a ImportResolver<'static>) -> types::Resolvers<'a> {
    types::Resolvers {
        story: resolver,
        component: resolver,
    }
}

#[test]
fn pass4b_storybook_import_skips_ignored_component_for_visible_fallback() {
    let fixture = crate::test_support::materialize_gitignore_fixture("pass4b-shadow");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let root = normalize_path(fixture.path());
    let visible = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect::<crate::fx::PathSet>();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);

    assert_eq!(
        resolver.resolve("./Button", &root.join("storybook/Button.stories.ts")),
        Some(root.join("storybook/Button.ts"))
    );
}

pub(super) fn react_component(name: &str, file: &str, children: Vec<ComponentRef>) -> ComponentFacts {
    ComponentFacts {
        name: name.to_string(),
        file: file.to_string(),
        environment: Environment::Client,
        has_state: false,
        has_props: false,
        passes_props: false,
        uses_memo: false,
        uses_context_provider: false,
        uses_suspense: false,
        fetches: Vec::new(),
        dependencies: Vec::new(),
        children,
        returns_only_null: false,
        rendered: Vec::new(),
        followed: Default::default(),
        locals: Default::default(),
        import_specifiers: Default::default(),
        inherited_from_children: None,
    }
}

#[test]
fn deferred_suppression_sources_use_prepared_component_text() {
    let root = fixture("comments");
    let component = types::Component {
        key: "components/DisabledFile.tsx#DisabledFile".to_string(),
        file: PathBuf::from("components/DisabledFile.tsx"),
        repo_file: "components/DisabledFile.tsx".to_string(),
        project_file: "components/DisabledFile.tsx".to_string(),
        export_name: "DisabledFile".to_string(),
        line: 2,
        explicit: true,
    };
    let path = normalize_path(&root.join(&component.file));
    let prepared_without_directive = crate::codebase::check_facts::CheckFactMap {
        ts: crate::codebase::ts_source::FileIdMap::from([(
            path.clone(),
            std::sync::Arc::new(crate::codebase::check_facts::CheckFileFacts {
                source: Some("export function DisabledFile() { return <div />; }".into()),
                ..Default::default()
            }),
        )])
        .into_iter()
        .collect(),
        ..Default::default()
    };

    let indexed = suppression::component_suppression_sources(
        &root,
        std::slice::from_ref(&component),
        &prepared_without_directive,
    );
    // The fixture on disk is disabled, but the prepared source is authoritative.
    assert!(!suppression::component_is_suppressed(
        &root, &indexed, &component,
    ));

    let prepared_with_directive = crate::codebase::check_facts::CheckFactMap {
        ts: crate::codebase::ts_source::FileIdMap::from([(
            path,
            std::sync::Arc::new(crate::codebase::check_facts::CheckFileFacts {
                source: Some(
                    "// no-mistakes-disable-file require-storybook-stories: prepared exemption\n\
                     export function DisabledFile() { return <div />; }"
                        .into(),
                ),
                ..Default::default()
            }),
        )])
        .into_iter()
        .collect(),
        ..Default::default()
    };
    let indexed = suppression::component_suppression_sources(
        &root,
        std::slice::from_ref(&component),
        &prepared_with_directive,
    );

    assert!(suppression::component_is_suppressed(
        &root, &indexed, &component,
    ));
}

// Output cases moved to cli_rra_snapshot_require_storybook_stories.

pub(super) fn react_facts(
    components: Vec<ComponentFacts>,
) -> std::sync::Arc<crate::react_traits::analyze::file::FileAnalysis> {
    crate::react_traits::analyze::file::FileAnalysis {
        forwards: Vec::new(),
        components: components.into(),
    }
    .into()
}

#[test]
fn rule_target_validation_and_unknown_projects_are_handled() {
    let root = fixture("missing");
    let mut invalid = config(
        r#"
stories: ["stories/**/*.stories.tsx"]
"#,
    );
    invalid.projects.insert(
        "api".to_string(),
        Project {
            root: Some(".".to_string()),
            ..Default::default()
        },
    );
    invalid.rules[0].projects = vec!["web".to_string(), "api".to_string()];

    let error = check(&root, &invalid, None).unwrap_err().to_string();
    assert!(error.contains("requires exactly one project target"));
}

#[test]
fn standalone_check_accepts_explicit_relative_and_absolute_tsconfig_paths() {
    let root = fixture("covered");
    let config = config(
        r#"
include_all_react_named_exports: true
"#,
    );
    let relative_findings =
        check(&root, &config, Some(std::path::Path::new("tsconfig.json"))).unwrap();
    assert!(relative_findings.is_empty(), "{relative_findings:#?}");

    // Keep both forms covered: integrations commonly resolve --tsconfig before
    // passing it to this standalone API, while the CLI passes relative paths.
    let absolute_tsconfig = root.join("tsconfig.json");
    let absolute_findings = check(&root, &config, Some(&absolute_tsconfig)).unwrap();
    assert!(absolute_findings.is_empty(), "{absolute_findings:#?}");
}

#[test]
fn standalone_check_reports_an_explicit_missing_tsconfig() {
    let root = fixture("covered");
    let config = config(
        r#"
include_all_react_named_exports: true
"#,
    );

    let error = check(
        &root,
        &config,
        Some(std::path::Path::new("missing-tsconfig.json")),
    )
    .unwrap_err();

    assert!(
        error.to_string().contains("missing-tsconfig.json"),
        "{error:#}"
    );
}

#[test]
fn standalone_check_uses_package_local_aliases_for_stories_and_reexports() {
    let fixture = crate::test_support::materialize_gitignore_fixture("storybook-workspace-alias");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let config = crate::config::v2::load_v2_config(fixture.path(), None).unwrap();

    let findings = check(fixture.path(), &config, None).unwrap();

    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn standalone_check_seeds_configured_project_roots_outside_workspaces() {
    let fixture = crate::test_support::materialize_gitignore_fixture("storybook-project-tsconfigs");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let config = crate::config::v2::load_v2_config(fixture.path(), None).unwrap();

    let findings = check(fixture.path(), &config, None).unwrap();

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "packages/ignored/src/Button.tsx");
}

fn scope_config(name: &str) -> NoMistakesConfig {
    let root = fixture("project-include-scope");
    crate::config::v2::load_v2_config(&root, Some(&root.join(name))).unwrap()
}

#[test]
fn multiple_project_targets_are_rejected_when_the_configuration_loads() {
    let root = fixture("project-include-scope");
    let config = "invalid-multiple-targets.yml";
    let direct = crate::config::v2::load_v2_config(&root, Some(&root.join(config)))
        .unwrap_err()
        .to_string();
    let aggregate = crate::codebase::rules::run_check(&root, Some(&root.join(config)), None)
        .unwrap_err()
        .to_string();
    assert!(direct.contains("requires exactly one project target"));
    assert_eq!(direct, aggregate);
}

#[test]
fn project_scope_direct_matches_aggregate() {
    let root = fixture("project-include-scope");
    for config in [
        "generic-include.yml",
        "overlapping-projects.yml",
        "exclude-repository-relative.yml",
        "exclude-project-relative.yml",
        "options-include.yml",
        "additive-options-include.yml",
    ] {
        let direct = check(&root, &scope_config(config), None).unwrap();
        let aggregate =
            crate::codebase::rules::run_check(&root, Some(&root.join(config)), None).unwrap();
        assert_eq!(direct, aggregate, "{config}");
    }
}

fn audit_report(root: &std::path::Path, config: &str, audit: bool) -> serde_json::Value {
    let json = crate::test_support::check_json(
        serde_json::json!({ "root": root, "config": root.join(config), "includeSuppressed": audit })
            .to_string(),
    )
    .unwrap();
    crate::test_support::without_hygiene_advisory_json(serde_json::from_str(&json).unwrap())
}

#[test]
fn malformed_selected_direct_matches_aggregate() {
    let root = fixture("malformed-selected");
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    assert!(check(&root, &config, None).is_err());
    assert!(crate::codebase::rules::run_check(&root, None, None).is_err());
    let report = crate::test_support::check_json(
        serde_json::json!({"root": root}).to_string(),
    )
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert!(report["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|failure| failure["consumer"] == RULE_ID));
}

#[test]
fn malformed_selected_audit_records_only_real_suppressions() {
    let root = fixture("malformed-selected");
    for config in [".no-mistakes.yml", "advise.yml", "ignore.yml"] {
        let baseline = audit_report(&root, config, false);
        let audit = audit_report(&root, config, true);
        assert_eq!(audit["rules"], baseline["rules"]);
        assert_eq!(audit["advisories"], baseline["advisories"]);
        let suppressed = audit["suppressed"].as_array().unwrap();
        if config == "ignore.yml" {
            assert!(suppressed.is_empty(), "{audit}");
        } else {
            assert_eq!(suppressed.len(), 2, "{audit}");
            assert_eq!(
                suppressed
                    .iter()
                    .map(|finding| finding["file"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                ["components/FileDisabled.tsx", "components/LineDisabled.tsx"]
            );
            assert!(suppressed.iter().all(|finding| finding["line"] == 1
                && finding["reason"]
                    .as_str()
                    .unwrap()
                    .contains("coverage is incomplete")));
        }
    }
}

#[test]
fn malformed_story_direct_matches_aggregate() {
    let root = fixture("malformed-stories");
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    assert!(check(&root, &config, None).is_err());
    assert!(crate::codebase::rules::run_check(&root, None, None).is_err());
    let report = crate::test_support::check_json(
        serde_json::json!({"root": root}).to_string(),
    )
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert!(report["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|failure| failure["consumer"] == RULE_ID));
}

#[test]
fn malformed_story_audit_preserves_suppressed_channel() {
    let root = fixture("malformed-stories");
    for (config, suppressed) in [
        (".no-mistakes.yml", 2),
        ("advise.yml", 2),
        ("ignore.yml", 0),
        ("suppressed.yml", 2),
        ("filtered.yml", 0),
    ] {
        let baseline = audit_report(&root, config, false);
        let audit = audit_report(&root, config, true);
        assert_eq!(audit["rules"], baseline["rules"]);
        assert_eq!(audit["advisories"], baseline["advisories"]);
        assert_eq!(
            audit["suppressed"].as_array().unwrap().len(),
            suppressed,
            "{config}: {audit}"
        );
    }
}

#[test]
fn invalid_encoded_story_reports_repo_relative_parse_error_through_public_checks() {
    let root = fixture("unreadable-story");
    let cfg = crate::config::v2::load_v2_config(&root, None).unwrap();
    let direct = check(&root, &cfg, None).unwrap_err();
    let source = direct
        .downcast_ref::<crate::codebase::check_outcome::CheckInputFailure>()
        .unwrap();
    assert!(source.file.as_ref().unwrap().ends_with("Card.stories.tsx"));
    assert!(crate::codebase::rules::run_check(&root, None, None).is_err());
    let json = crate::test_support::check_json(
        serde_json::json!({ "root": root }).to_string(),
    )
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    let diagnostics = report["rules"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{report}");
    assert_eq!(diagnostics[0]["file"], "Card.stories.tsx");
    assert!(diagnostics[0]["message"]
        .as_str()
        .unwrap()
        .contains("syntax error: File appears to be binary"));
    assert!(!diagnostics[0]["message"]
        .as_str()
        .unwrap()
        .contains(root.to_str().unwrap()));
    assert!(!report["incomplete"].as_array().unwrap().is_empty());
}

#[test]
fn wrapped_component_factory_and_reused_local_after_nested_call_are_reported() {
    let root = fixture("hoc-factory-and-reuse");
    let cfg_path = root.join("../../configs/hoc.yml");
    let json = crate::test_support::check_json(
        serde_json::json!({ "root": root, "config": cfg_path }).to_string(),
    )
    .unwrap();
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    let mut reported: Vec<(&str, &str)> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["rule"] == RULE_ID)
        .map(|row| (row["file"].as_str().unwrap(), row["message"].as_str().unwrap()))
        .collect();
    reported.sort_unstable();
    assert_eq!(reported.len(), 2, "{report}");
    assert!(reported.iter().any(|(_, msg)| msg.contains("`FactoryBanner`")));
    assert!(reported.iter().any(|(_, msg)| msg.contains("`ReusedPanel`")));
    assert!(reported.iter().all(|(_, msg)| !msg.contains("Covered")));
}
