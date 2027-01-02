use super::*;

fn project(
    name: &str,
    include: &[&str],
    exclude: &[&str],
    config: Option<&str>,
    runner: Option<&str>,
    scope: Option<&str>,
) -> ConfigProject<(), (), (), ()> {
    ConfigProject {
        config: config.map(str::to_string),
        run_config: None,
        workspace: false,
        policy_name: Some(name.to_string()),
        runner_project_arg: runner.map(str::to_string),
        scope: scope.map(str::to_string),
        include: include.iter().map(|item| item.to_string()).collect(),
        exclude: exclude.iter().map(|item| item.to_string()).collect(),
        jest: None,
        directory_fallback: None,
        declared_deadlines: Default::default(),
        unproven_include: Vec::new(),
        any_folder: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_conditions: Default::default(),
        runtime_aliases: Default::default(),
        unread_vitest_aliases: Vec::new(),
        additional_suites: Vec::new(),
        vitest_concurrent: false,
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: Vec::new(),
        module_name_mapper: Vec::new(),
        jest_environment: Default::default(),
    }
}

#[test]
fn merge_pushes_new_project_when_no_policy_name_matches() {
    let mut projects = vec![project(
        "unit",
        &["src/**/*.test.ts"],
        &[],
        None,
        None,
        None,
    )];

    merge_explicit_project(
        &mut projects,
        project("integration", &["tests/**/*.ts"], &[], None, None, None),
    );

    assert_eq!(projects.len(), 2);
    assert_eq!(projects[1].policy_name.as_deref(), Some("integration"));
}

#[test]
fn merge_preserves_existing_globs_when_explicit_project_omits_them() {
    let mut projects = vec![project(
        "unit",
        &["src/**/*.test.ts"],
        &["src/generated/**"],
        Some("vitest.config.mts"),
        None,
        Some("src"),
    )];

    merge_explicit_project(
        &mut projects,
        project("unit", &[], &[], None, Some("unit"), None),
    );

    assert_eq!(projects[0].include, vec!["src/**/*.test.ts"]);
    assert_eq!(projects[0].exclude, vec!["src/generated/**"]);
    assert_eq!(projects[0].config.as_deref(), Some("vitest.config.mts"));
    assert_eq!(projects[0].runner_project_arg.as_deref(), Some("unit"));
    assert_eq!(projects[0].scope.as_deref(), Some("src"));
}

#[test]
fn merge_overlays_non_empty_explicit_fields() {
    let mut projects = vec![project(
        "unit",
        &["old/**"],
        &["old-ignore/**"],
        None,
        None,
        None,
    )];

    merge_explicit_project(
        &mut projects,
        project(
            "unit",
            &["new/**"],
            &["new-ignore/**"],
            Some("new.config.mts"),
            Some("new-unit"),
            Some("new"),
        ),
    );

    assert_eq!(projects[0].include, vec!["new/**"]);
    assert_eq!(projects[0].exclude, vec!["new-ignore/**"]);
    assert_eq!(projects[0].config.as_deref(), Some("new.config.mts"));
    assert_eq!(projects[0].runner_project_arg.as_deref(), Some("new-unit"));
    assert_eq!(projects[0].scope.as_deref(), Some("new"));
}

#[test]
fn merge_clears_existing_excludes_when_explicit_include_has_no_excludes() {
    let mut projects = vec![project(
        "unit",
        &["old/**"],
        &["old-ignore/**"],
        None,
        None,
        None,
    )];

    merge_explicit_project(
        &mut projects,
        project("unit", &["new/**"], &[], None, None, None),
    );

    assert_eq!(projects[0].include, vec!["new/**"]);
    assert!(projects[0].exclude.is_empty());
}

#[test]
fn merge_replaces_the_unread_patterns_with_the_explicit_ones() {
    let mut unread = project("unit", &["src/**"], &[], None, None, None);
    unread.unproven_include = vec!["**/*.test.ts".to_string()];
    assert_eq!(unread.proven_include(), ["src/**"]);
    assert_eq!(unread.possible_include(), ["src/**", "**/*.test.ts"]);
    let mut projects = vec![unread];

    merge_explicit_project(
        &mut projects,
        project("unit", &["new/**"], &[], None, None, None),
    );

    assert_eq!(projects[0].possible_include(), ["new/**"]);
}

/// A guessed `root` leaves the read patterns without a proven folder.
#[test]
fn a_read_pattern_below_a_guessed_root_is_not_proven() {
    let mut unread = project("unit", &["src/**"], &[], None, None, None);
    unread.unproven_include = vec!["src/**".to_string(), "**/*.test.ts".to_string()];

    assert!(unread.proven_include().is_empty());
    assert_eq!(unread.possible_include(), ["src/**", "**/*.test.ts"]);
}

#[test]
fn run_config_with_imported_preserves_listing_and_appends_bases() {
    let mut proj = project("unit", &[], &[], Some("jest.main.cjs"), None, None);

    proj.run_config = RunConfig::with_imported(None, vec!["base-a.cjs".into()]);
    proj.run_config = RunConfig::with_imported(proj.run_config, vec!["base-b.cjs".into()]);
    assert_eq!(proj.additional_config(), None);
    assert_eq!(proj.additional_configs(), vec!["base-a.cjs", "base-b.cjs"]);

    proj.run_config = RunConfig::with_imported(
        Some(RunConfig::AlsoReads("jest.list.cjs".into())),
        vec!["base-a.cjs".into()],
    );
    proj.run_config = RunConfig::with_imported(proj.run_config, vec!["base-b.cjs".into()]);
    assert_eq!(proj.command_config(), Some("jest.main.cjs"));
    assert_eq!(proj.additional_config(), Some("jest.list.cjs"));
    assert_eq!(
        proj.additional_configs(),
        vec!["jest.list.cjs", "base-a.cjs", "base-b.cjs"]
    );
}
