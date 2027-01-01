use super::path_globs::validate_playwright_selector_wrappers;
use super::validate_v2_config;
use crate::v2::schema::{
    NamedFullSuiteTrigger, NoMistakesConfig, PlaywrightSelectorWrapper, Project, RuleDef,
    TestPlanProjectDependency, TestPlanTargetedProjectDependency,
};
use std::path::{Path, PathBuf};

fn wrapper(module: &str, export: &str, test_id_argument: usize) -> PlaywrightSelectorWrapper {
    PlaywrightSelectorWrapper {
        module: module.to_string(),
        export: export.to_string(),
        test_id_argument,
    }
}

#[test]
fn selector_wrapper_identity_fields_must_not_be_blank() {
    let module_error = validate_playwright_selector_wrappers(&[wrapper(" ", "find", 0)])
        .unwrap_err()
        .to_string();
    assert!(module_error.contains(".module must not be blank"));

    let export_error = validate_playwright_selector_wrappers(&[wrapper("./helpers", " ", 0)])
        .unwrap_err()
        .to_string();
    assert!(export_error.contains(".export must not be blank"));
}

#[test]
fn selector_wrapper_duplicate_arguments_must_not_conflict() {
    validate_playwright_selector_wrappers(&[
        wrapper("./helpers", "find", 1),
        wrapper("./helpers", "find", 1),
    ])
    .unwrap();

    let error = validate_playwright_selector_wrappers(&[
        wrapper("./helpers", "find", 0),
        wrapper("./helpers", "find", 1),
    ])
    .unwrap_err()
    .to_string();
    assert!(error.contains("conflicting testIdArgument values 0 and 1"));
}

#[test]
fn targeted_full_suite_trigger_validates_paths_and_targets() {
    let cases = [
        (
            Vec::new(),
            vec!["unit".to_string()],
            "paths must not be empty",
        ),
        (
            vec!["src/**".to_string()],
            Vec::new(),
            "targets must not be empty",
        ),
        (
            vec!["src/**".to_string()],
            vec![" ".to_string()],
            "targets[0] must not be blank",
        ),
        (
            vec!["[".to_string()],
            vec!["unit".to_string()],
            "contains invalid glob",
        ),
        (
            vec!["!".to_string()],
            vec!["unit".to_string()],
            "paths[0] must not be blank",
        ),
    ];
    for (paths, targets, expected) in cases {
        let mut config = NoMistakesConfig::default();
        config
            .projects
            .insert("app".to_string(), Project::default());
        config.test_plan.vitest.full_suite_triggers.projects.insert(
            "app".to_string(),
            TestPlanProjectDependency::Targeted(TestPlanTargetedProjectDependency {
                paths,
                targets,
                include_changed_tests: None,
            }),
        );
        let error = validate_v2_config(&config, Path::new("config.yml"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("config.yml.testPlan.vitest.fullSuiteTriggers.projects.app"));
    }

    let mut config = NoMistakesConfig::default();
    config.test_plan.vitest.full_suite_triggers.projects.insert(
        "missing".to_string(),
        TestPlanProjectDependency::Targeted(TestPlanTargetedProjectDependency {
            paths: vec!["src/**".to_string()],
            targets: vec!["unit".to_string()],
            include_changed_tests: None,
        }),
    );
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains(
        "testPlan.vitest.fullSuiteTriggers.projects.missing references missing top-level projects.missing"
    ));

    let mut legacy = NoMistakesConfig::default();
    legacy
        .projects
        .insert("app".to_string(), Project::default());
    legacy
        .test_plan
        .vitest
        .full_suite_triggers
        .projects
        .insert("app".to_string(), TestPlanProjectDependency::All(true));
    validate_v2_config(&legacy, Path::new("config.yml")).unwrap();
}

#[test]
fn project_and_rule_globs_surface_validation_context() {
    let mut project_config = NoMistakesConfig::default();
    project_config.projects.insert(
        "app".to_string(),
        Project {
            include: vec!["[".to_string()],
            ..Default::default()
        },
    );
    let project_error = validate_v2_config(&project_config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(
        project_error.contains("projects.app.include[0]: contains invalid glob `[`"),
        "{project_error}"
    );

    let mut rule_config = NoMistakesConfig::default();
    rule_config.rules.push(RuleDef {
        rule: "unrelated-rule".to_string(),
        exclude: vec!["[".to_string()],
        ..Default::default()
    });
    let rule_error = validate_v2_config(&rule_config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(
        rule_error.contains("rules[0] (unrelated-rule).exclude[0]: contains invalid glob `[`"),
        "{rule_error}"
    );
}

#[test]
fn named_triggers_are_validated_for_every_test_plan_framework() {
    let mut config = NoMistakesConfig::default();
    config
        .test_plan
        .python
        .full_suite_triggers
        .triggers
        .push(NamedFullSuiteTrigger {
            name: "resources".to_string(),
            paths: vec!["[".to_string()],
            task_inputs: Vec::new(),
            targets: Vec::new(),
            tests: Vec::new(),
            superseded_by_changes: false,
            include_changed_tests: None,
        });
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    let needle = "config.yml.testPlan.python.fullSuiteTriggers.triggers[0]";
    assert!(error.contains(needle), "{error}");
    assert!(error.contains("contains invalid glob"), "{error}");
}

#[test]
fn changed_test_policy_is_rejected_for_programmatic_legacy_named_trigger() {
    let mut config = NoMistakesConfig::default();
    config
        .test_plan
        .vitest
        .full_suite_triggers
        .triggers
        .push(NamedFullSuiteTrigger {
            name: "legacy".to_string(),
            paths: vec!["src/**".to_string()],
            task_inputs: Vec::new(),
            targets: Vec::new(),
            tests: Vec::new(),
            superseded_by_changes: false,
            include_changed_tests: Some(false),
        });
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    let msg = "config.yml.testPlan.vitest.fullSuiteTriggers.triggers[0].includeChangedTests requires non-empty targets";
    assert!(error.contains(msg));
}

#[test]
fn kotlin_targeted_project_triggers_require_a_top_level_project() {
    let mut config = NoMistakesConfig::default();
    config.test_plan.kotlin.full_suite_triggers.projects.insert(
        "missing".to_string(),
        TestPlanProjectDependency::Targeted(TestPlanTargetedProjectDependency {
            paths: vec!["src/**".to_string()],
            targets: vec!["unit".to_string()],
            include_changed_tests: None,
        }),
    );
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains(
        "testPlan.kotlin.fullSuiteTriggers.projects.missing references missing top-level projects.missing"
    ));
}

#[test]
fn elixir_targeted_project_triggers_require_a_top_level_project() {
    let mut config = NoMistakesConfig::default();
    config.test_plan.elixir.full_suite_triggers.projects.insert(
        "missing".to_string(),
        TestPlanProjectDependency::Targeted(TestPlanTargetedProjectDependency {
            paths: vec!["src/**".to_string()],
            targets: vec!["unit".to_string()],
            include_changed_tests: None,
        }),
    );
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains(
        "testPlan.elixir.fullSuiteTriggers.projects.missing references missing top-level projects.missing"
    ));
}

#[test]
fn dart_targeted_project_triggers_require_a_top_level_project() {
    let mut config = NoMistakesConfig::default();
    config.test_plan.dart.full_suite_triggers.projects.insert(
        "missing".to_string(),
        TestPlanProjectDependency::Targeted(TestPlanTargetedProjectDependency {
            paths: vec!["src/**".to_string()],
            targets: vec!["unit".to_string()],
            include_changed_tests: None,
        }),
    );
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains(
        "testPlan.dart.fullSuiteTriggers.projects.missing references missing top-level projects.missing"
    ));
}

#[test]
fn find_config_root_and_empty_rule_names() {
    assert_eq!(
        super::find_config_root(Path::new("/repo")),
        PathBuf::from("/repo")
    );
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: "  ".to_string(),
        ..Default::default()
    });
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("rules[0].rule is required"));
}

#[test]
fn fragment_deserialize_without_provenance_uses_fallback_message() {
    let value: serde_yaml::Value = serde_yaml::from_str("rules: bad").unwrap();
    let error = super::fragment_validation::deserialize(
        value,
        &super::super::schema::ConfigProvenance::default(),
        &[],
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("failed to deserialize merged configuration"),
        "{error}"
    );
}

#[test]
fn fragment_validation_drops_location_when_the_origin_is_unrecorded() {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: "some-rule".to_string(),
        projects: vec!["missing".to_string()],
        ..RuleDef::default()
    });
    let missing = super::fragment_validation::validate(
        &config,
        &crate::v2::schema::ConfigProvenance::default(),
        &[],
        Path::new("config.yml"),
    )
    .unwrap_err()
    .to_string();
    assert!(
        missing.contains("undeclared project `missing`"),
        "{missing}"
    );

    let mut provenance = crate::v2::schema::ConfigProvenance::default();
    provenance.insert(
        crate::source_locations::ConfigPath::default()
            .key("rules")
            .index(0)
            .key("projects")
            .index(0),
        PathBuf::from("other.yml"),
        crate::source_locations::ConfigPath::default(),
    );
    let elsewhere =
        super::fragment_validation::validate(&config, &provenance, &[], Path::new("config.yml"))
            .unwrap_err()
            .to_string();
    assert!(
        elsewhere.contains("undeclared project `missing`"),
        "{elsewhere}"
    );

    let mut unparsed_provenance = crate::v2::schema::ConfigProvenance::default();
    unparsed_provenance.insert(
        crate::source_locations::ConfigPath::default()
            .key("rules")
            .index(0)
            .key("projects")
            .index(0),
        PathBuf::from("other"),
        crate::source_locations::ConfigPath::default(),
    );
    let documents = [super::ConfigDocument {
        path: PathBuf::from("other"),
        section: None,
        source: "rules: {}\n".to_string(),
    }];
    let unparsed = super::fragment_validation::validate(
        &config,
        &unparsed_provenance,
        &documents,
        Path::new("config.yml"),
    )
    .unwrap_err()
    .to_string();
    assert!(
        unparsed.contains("undeclared project `missing`"),
        "{unparsed}"
    );
}

#[test]
fn fragment_finish_keeps_setup_files_when_provenance_is_missing() {
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.projects.insert(
        "web".to_string(),
        crate::v2::schema::TestProjectPolicy {
            include: vec!["src/**".to_string()],
            setup_files: vec!["setup.ts".to_string()],
            ..crate::v2::schema::TestProjectPolicy::default()
        },
    );
    super::fragment_validation::finish(Path::new("."), &mut config, &[], Path::new("config.yml"))
        .unwrap();
    let policy = &config.tests.vitest.projects["web"];
    let recorded = policy
        .setup_declaration_paths
        .first()
        .expect("setup file path");
    assert!(recorded.ends_with("config.yml"), "{recorded:?}");
    assert_eq!(policy.declaration_path.as_deref(), Some(recorded.as_path()));

    let mut bare = NoMistakesConfig::default();
    bare.tests.vitest.projects.insert(
        "api".to_string(),
        crate::v2::schema::TestProjectPolicy::default(),
    );
    super::fragment_validation::finish(Path::new("."), &mut bare, &[], Path::new("config.yml"))
        .unwrap();
    let bare_policy = &bare.tests.vitest.projects["api"];
    assert!(bare_policy.setup_declaration_paths.is_empty());
    assert!(bare_policy.declaration_path.is_none());
}

#[test]
fn fragment_deserialize_ignores_provenance_for_another_file() {
    let value: serde_yaml::Value = serde_yaml::from_str("rules: bad").unwrap();
    let mut provenance = crate::v2::schema::ConfigProvenance::default();
    provenance.insert(
        crate::source_locations::ConfigPath::default().key("rules"),
        PathBuf::from("other.yml"),
        crate::source_locations::ConfigPath::default(),
    );
    let documents = [super::ConfigDocument {
        path: PathBuf::from("root.yml"),
        section: None,
        source: "rules: bad\n".to_string(),
    }];
    let error = super::fragment_validation::deserialize(value, &provenance, &documents)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("failed to deserialize merged configuration"),
        "{error}"
    );
}

#[test]
fn empty_change_category_test_glob_fails_at_load() {
    let mut config = NoMistakesConfig::default();
    config.changes.categories.insert(
        "api".to_string(),
        crate::v2::schema::ChangeCategory {
            paths: vec!["src/**".to_string()],
            tests: vec![String::new()],
            ..crate::v2::schema::ChangeCategory::default()
        },
    );
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("empty glob"), "{error}");
}

#[test]
fn legacy_project_triggers_without_a_top_level_project_still_validate() {
    let mut config = NoMistakesConfig::default();
    let projects = &mut config.test_plan.dotnet.full_suite_triggers.projects;
    projects.insert("all".to_string(), TestPlanProjectDependency::All(true));
    projects.insert(
        "paths".to_string(),
        TestPlanProjectDependency::Patterns(vec!["Clients.sln".to_string()]),
    );
    validate_v2_config(&config, Path::new("config.yml")).unwrap();

    config.test_plan.dotnet.full_suite_triggers.projects.insert(
        "blank".to_string(),
        TestPlanProjectDependency::Patterns(vec![" ".to_string()]),
    );
    let error = validate_v2_config(&config, Path::new("config.yml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("must not be blank"), "{error}");
}

#[test]
fn invalid_config_globs_name_the_declaring_file_and_field() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/invalid-config-globs");
    for (case, field) in [
        ("catalog", "postgresCatalog.sqlInclude[0]"),
        ("project", "projects.api.postgres.sqlInclude[0]"),
        ("selector", "tests.playwright.selectorExclude[0]"),
        ("runner", "tests.vitest.configs"),
        ("list", "tests.jest.configs[1]"),
        ("bun", "tests.bun.configs"),
    ] {
        let dir = root.join(case);
        let config = if case == "project" {
            ".no-mistakes/projects/api.yml"
        } else {
            ".no-mistakes.yml"
        };
        let result = super::load_v2_config_from_visible(&dir, None, &[dir.join(config)]);
        let error = result.unwrap_err().to_string();
        let file = match case {
            "project" => "projects/api.yml:3",
            "catalog" => ".no-mistakes.yml:2",
            _ => ".no-mistakes.yml:1",
        };
        assert!(error.contains(&format!("{file}: {field}:")), "{error}");
        assert!(error.contains("missing ']'"), "{error}");
        let pattern = match case {
            "runner" => "apps/[ab*/vitest.config.ts",
            "list" => "apps/[ab*/jest.config.js",
            "bun" => "apps/[ab*/bunfig.toml",
            _ => continue,
        };
        let expected = format!(
            "{file}: {field}: contains invalid glob `{pattern}`: unclosed character class; \
             missing ']'. Fix the glob syntax or remove this entry."
        );
        assert!(error.ends_with(&expected), "{error}");
    }
}
