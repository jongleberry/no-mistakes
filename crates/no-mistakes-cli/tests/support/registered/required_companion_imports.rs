use crate::codebase::rules::required_companion_imports::{
    check_with_files, check_with_files_sources_and_facts, configure_fact_plan, RULE_ID,
};
use crate::config::v2::{
    schema::{Project, RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};

mod prepared;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/required-companion-imports")
            .join(name),
    )
}

fn file_imports(root: &Path, rel: &str, expected_specifier: &str) -> bool {
    let sources = crate::codebase::rules::source_store_for_files(&[root.join(rel)]);
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            Vec::new(),
            Vec::new(),
            crate::codebase::check_facts::CheckFactPlan {
                production_import_paths: std::sync::Arc::new(
                    [root.join(rel)].into_iter().collect(),
                ),
                ..Default::default()
            },
            None,
            sources,
        );
    use crate::codebase::dependencies::graph::TsFactLookup;
    facts
        .get_production_imports(&root.join(rel))
        .unwrap()
        .iter()
        .any(|import| !import.computed && import.specifier == expected_specifier)
}

fn config(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

#[test]
fn requires_companion_file_importing_rendered_specifier() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/components/Button.tsx"),
        root.join("src/components/Button.stories.tsx"),
        root.join("src/components/Card.tsx"),
        root.join("src/components/Card.stories.tsx"),
        root.join("src/components/Internal.tsx"),
        root.join("src/components/nested/Nested.tsx"),
    ];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceDirs: [src/components]
directChildOnly: true
sourceExtensions: [.tsx]
excludeBasenames: [Internal.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
stripSourcePrefix: ./src/
"#,
        ),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "src/components/Card.tsx");
    assert!(findings[0].message.contains("@/components/Card"));
}

#[test]
fn include_filter_selects_sources_without_hiding_companions() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/components/Button.tsx"),
        root.join("src/components/Button.stories.tsx"),
        root.join("src/components/Card.tsx"),
        root.join("src/components/Card.stories.tsx"),
    ];
    let mut config = config(
        r#"
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
    );
    config.rules[0].include = vec!["src/components/Button.tsx".to_string()];
    let findings = check_with_files(&root, &config, &files).unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn source_names_are_escaped_before_building_companion_globs() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/components/[id].tsx"),
        root.join("src/components/[id].stories.tsx"),
    ];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn commented_companion_imports_do_not_satisfy_requirement() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/components/Commented.tsx"),
        root.join("src/components/Commented.stories.tsx"),
    ];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "src/components/Commented.tsx");
}

#[test]
fn root_level_sources_normalize_empty_source_dir_in_companion_globs() {
    let root = fixture_root("fixture");
    let files = vec![root.join("Root.tsx"), root.join("Root.stories.tsx")];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "./{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn typescript_companion_imports_are_parsed() {
    assert!(file_imports(
        &fixture_root("fixture"),
        "src/components/Plain.story.ts",
        "@/components/Plain"
    ));
}

#[test]
fn declaration_files_are_not_source_candidates() {
    let root = fixture_root("fixture");
    let files = vec![root.join("src/components/Button.d.ts")];
    let findings = check_with_files(
        &root,
        &config(
            r#"
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn source_globs_and_prefix_excludes_can_narrow_candidates() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/components/Button.tsx"),
        root.join("src/components/Button.stories.tsx"),
        root.join("src/components/SkipWidget.tsx"),
    ];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceGlobs: ["src/components/Button.tsx"]
sourceExtensions: [.tsx]
excludePrefixes: [Skip]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn source_globs_normalize_relative_prefixes() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/components/Button.tsx"),
        root.join("src/components/Button.stories.tsx"),
        root.join("src/components/Card.tsx"),
    ];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceGlobs: ["./src/components/Button.tsx"]
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn source_globs_match_project_relative_paths() {
    let root = fixture_root("fixture");
    let mut config = config(
        r#"
sourceGlobs: ["src/components/Button.tsx"]
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
stripSourcePrefix: packages/app/src/
"#,
    );
    config.projects.insert(
        "app".to_string(),
        Project {
            root: Some("packages/app".to_string()),
            ..Default::default()
        },
    );
    config.rules[0].projects = vec!["app".to_string()];
    let files = vec![
        root.join("packages/app/src/components/Button.tsx"),
        root.join("packages/app/src/components/Button.stories.tsx"),
    ];
    let findings = check_with_files(&root, &config, &files).unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn source_dirs_match_project_relative_paths() {
    let root = fixture_root("fixture");
    let mut config = config(
        r#"
sourceDirs: [src/components]
directChildOnly: true
sourceExtensions: [.tsx]
companionGlobs: ["src/components/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
stripSourcePrefix: packages/app/src/
"#,
    );
    config.projects.insert(
        "app".to_string(),
        Project {
            root: Some("packages/app".to_string()),
            ..Default::default()
        },
    );
    config.rules[0].projects = vec!["app".to_string()];
    let files = vec![
        root.join("packages/app/src/components/Button.tsx"),
        root.join("packages/app/src/components/Button.stories.tsx"),
        root.join("packages/app/src/other/Outside.tsx"),
    ];
    let findings = check_with_files(&root, &config, &files).unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn strip_source_prefix_matches_project_relative_paths() {
    let root = fixture_root("fixture");
    let mut config = config(
        r#"
sourceGlobs: ["src/components/Button.tsx"]
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/{sourcePath}"
stripSourcePrefix: src/
"#,
    );
    config.projects.insert(
        "app".to_string(),
        Project {
            root: Some("packages/app".to_string()),
            ..Default::default()
        },
    );
    config.rules[0].projects = vec!["app".to_string()];
    let files = vec![
        root.join("packages/app/src/components/Button.tsx"),
        root.join("packages/app/src/components/Button.stories.tsx"),
    ];
    let findings = check_with_files(&root, &config, &files).unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn companion_globs_match_project_relative_paths() {
    let root = fixture_root("fixture");
    let mut config = config(
        r#"
sourceGlobs: ["src/components/Button.tsx"]
sourceExtensions: [.tsx]
companionGlobs: ["src/components/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
    );
    config.projects.insert(
        "app".to_string(),
        Project {
            root: Some("packages/app".to_string()),
            ..Default::default()
        },
    );
    config.rules[0].projects = vec!["app".to_string()];
    let files = vec![
        root.join("packages/app/src/components/Button.tsx"),
        root.join("packages/app/src/components/Button.stories.tsx"),
    ];
    let findings = check_with_files(&root, &config, &files).unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn reports_when_no_companion_file_exists() {
    let root = fixture_root("fixture");
    let files = vec![root.join("src/components/Missing.tsx")];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceExtensions: [.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("no companion file found"));
}

#[test]
fn default_extensions_recursive_dirs_and_side_effect_imports_are_supported() {
    let root = fixture_root("fixture");
    let files = vec![
        root.join("src/components/nested/Nested.tsx"),
        root.join("src/components/nested/Nested.stories.tsx"),
    ];
    let findings = check_with_files(
        &root,
        &config(
            r#"
sourceDirs: [src/components]
excludeBasenames: [Nested.stories.tsx]
companionGlobs: ["{sourceDir}/{sourceStem}.stories.tsx"]
specifierTemplate: "@/components/{sourceStem}"
"#,
        ),
        &files,
    )
    .unwrap();

    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

/// Regression: the aggregate filesystem task runs with the redirect rule
/// filtered out of the config, which used to make the prepared companion
/// selection unmatchable and abort the whole check.
#[test]
fn companion_imports_survive_redirect_rule_config_filtering() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/required-companion-imports/repository-scope-abort");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    let results =
        crate::check_runner::run_all_with_evidence(root, None, None, false, false).unwrap();

    let rules: Vec<&str> = results.rules.iter().map(|f| f.rule.as_str()).collect();
    assert!(rules.contains(&"required-companion-imports"), "{rules:?}");
    assert!(rules.contains(&"nextjs-redirect-destinations"), "{rules:?}");
}
