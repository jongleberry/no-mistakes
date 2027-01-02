use super::*;
use crate::configured_plan::vitest_setup_groups::{
    VitestSetupFallbackInputs, VitestSetupSelection,
};
use no_mistakes_core::codebase::test_discovery::TestExecutionTarget;
use no_mistakes_core::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use std::collections::BTreeMap;

fn project(scope: Option<&str>, setup: VitestSetupDependency) -> ConfigProject {
    ConfigProject {
        config: Some("vitest.config.ts".to_string()),
        run_config: None,
        workspace: false,
        policy_name: None,
        runner_project_arg: Some("unit".to_string()),
        scope: scope.map(str::to_string),
        include: Vec::new(),
        exclude: Vec::new(),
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
        vitest_setup: vec![setup],
        module_name_mapper: Vec::new(),
        jest_environment: Default::default(),
    }
}

fn setup(specifier: Option<&str>) -> VitestSetupDependency {
    let mut trigger_paths = BTreeSet::from([PathBuf::from("/repo/config/setup.ts")]);
    if specifier.is_some() {
        // Literal resolution candidates are retained on the parsed setup
        // dependency, including targets that no longer exist.
        trigger_paths.insert(PathBuf::from("/repo/config/missing.ts"));
    }
    VitestSetupDependency {
        field: VitestSetupField::SetupFiles,
        specifier: specifier.map(str::to_string),
        dynamic_expression: None,
        needs_final_catalog_reparse: false,
        unresolved_config_extends: None,
        config_extends_provenance: false,
        resolved_path: None,
        resolution_base: PathBuf::from("/repo/config"),
        declaration_path: PathBuf::from("/repo/config/setup.ts"),
        declaration_line: 7,
        trigger_paths,
        resolver_candidate_paths: BTreeSet::new(),
        conservative_specifiers: BTreeSet::new(),
        transitive_trigger_paths: BTreeSet::new(),
    }
}

fn discovered() -> DiscoveredTests {
    let unit = PathBuf::from("/repo/unit/a.test.ts");
    let other = PathBuf::from("/repo/other/b.test.ts");
    let target = |project: Option<&str>| TestExecutionTarget {
        cwd: None,
        runner: "vitest".to_string(),
        config: Some("vitest.config.ts".to_string()),
        workspace: false,
        project: project.map(str::to_string),
        base_command: Vec::new(),
        runner_args: Vec::new(),
    };
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![unit.clone(), other.clone()];
    discovered.targets_by_path = BTreeMap::from([
        (unit, vec![target(Some("unit"))]),
        (other, vec![target(Some("other"))]),
    ]);
    discovered
}

#[test]
fn dynamic_setup_falls_back_to_its_owner_scope() {
    let root = Path::new("/repo");
    let result = selection(
        root,
        &[root.join("config/setup.ts")],
        &[],
        Some(&[project(Some("unit"), setup(None))]),
        &discovered(),
        &HashSet::new(),
        10,
    )
    .expect("owner-scope change must be conservative");
    assert!(result.reason.contains("owning project"));
    assert_eq!(
        result
            .picked
            .iter()
            .map(|test| test.test_file.as_str())
            .collect::<Vec<_>>(),
        ["unit/a.test.ts"]
    );
}

#[test]
fn unresolved_literal_matches_deleted_extension_candidate() {
    let root = Path::new("/repo");
    let result = selection(
        root,
        &[],
        &[root.join("config/missing.ts")],
        Some(&[project(Some("unit"), setup(Some("./missing")))]),
        &discovered(),
        &HashSet::new(),
        10,
    )
    .expect("deleted literal candidate must trigger fallback");
    assert_eq!(result.picked.len(), 1);
    assert_eq!(result.picked[0].test_file, "unit/a.test.ts");
}

#[test]
fn dynamic_setup_tracks_imported_helper_outside_owner_scope() {
    let root = Path::new("/repo");
    let mut dynamic = setup(None);
    dynamic
        .trigger_paths
        .insert(root.join("config/helpers/resolve-setup.ts"));
    let project = project(Some("unit"), dynamic);
    let result = selection(
        root,
        &[root.join("config/helpers/resolve-setup.ts")],
        &[],
        Some(std::slice::from_ref(&project)),
        &discovered(),
        &HashSet::new(),
        10,
    )
    .expect("a dynamic setup helper must trigger the owning fallback");
    assert_eq!(result.picked.len(), 1);
    assert_eq!(result.picked[0].test_file, "unit/a.test.ts");

    let deleted = selection(
        root,
        &[],
        &[root.join("config/helpers/resolve-setup.ts")],
        Some(std::slice::from_ref(&project)),
        &discovered(),
        &HashSet::new(),
        10,
    )
    .expect("a deleted dynamic setup helper must trigger the owning fallback");
    assert_eq!(deleted.picked.len(), 1);
    assert_eq!(deleted.picked[0].test_file, "unit/a.test.ts");
}

#[test]
fn mixed_unresolved_and_deleted_resolved_setup_reasons_are_truthful() {
    let root = Path::new("/repo");
    let mut resolved = setup(Some("./resolved"));
    resolved.resolved_path = Some(root.join("config/resolved.ts"));
    resolved
        .transitive_trigger_paths
        .insert(root.join("config/resolved-helper.ts"));
    let mut project = project(Some("unit"), setup(None));
    project.vitest_setup.push(resolved);
    let result = selection(
        root,
        &[root.join("config/setup.ts")],
        &[root.join("config/resolved-helper.ts")],
        Some(&[project]),
        &discovered(),
        &HashSet::new(),
        10,
    )
    .expect("both setup fallback triggers must select the owner scope");
    assert!(result.reason.contains("could not be resolved statically"));
    assert!(result
        .reason
        .contains("transitive dependency of a resolved setup was deleted"));
}

#[test]
fn resolved_config_trigger_mixes_truthfully_with_unsafe_and_deleted_setups() {
    let root = Path::new("/repo");
    for (unsafe_setup, deleted, expected) in [
        (
            true,
            false,
            "Vitest setup dependencies could not be resolved statically and setup configuration changed",
        ),
        (
            false,
            true,
            "A transitive dependency of a resolved setup was deleted and setup configuration changed",
        ),
        (
            true,
            true,
            "Vitest setup dependencies could not be resolved statically, a transitive dependency of a resolved setup was deleted, and setup configuration changed",
        ),
    ] {
        let mut resolved = setup(Some("./resolved"));
        resolved.resolved_path = Some(root.join("config/resolved.ts"));
        resolved.trigger_paths.insert(root.join("config/helper.ts"));
        resolved
            .transitive_trigger_paths
            .insert(root.join("config/deleted.ts"));
        let mut project = project(Some("unit"), resolved);
        if unsafe_setup {
            project.vitest_setup.push(setup(None));
        }
        let changed = if unsafe_setup {
            vec![root.join("config/helper.ts"), root.join("config/setup.ts")]
        } else {
            vec![root.join("config/helper.ts")]
        };
        let deleted = if deleted {
            vec![root.join("config/deleted.ts")]
        } else {
            Vec::new()
        };
        let result = selection(
            root,
            &changed,
            &deleted,
            Some(&[project]),
            &discovered(),
            &HashSet::new(),
            10,
        )
        .expect("mixed configuration fallback must be conservative");
        assert!(result.reason.contains(expected), "{result:#?}");
    }
}

#[test]
fn known_owner_without_eligible_tests_does_not_widen_to_framework() {
    let root = Path::new("/repo");
    let mut discovered = discovered();
    discovered.targets_by_path.clear();
    let result = selection(
        root,
        &[root.join("unit/src/service.ts")],
        &[],
        Some(&[project(Some("unit"), setup(None))]),
        &discovered,
        &HashSet::new(),
        10,
    )
    .expect("known owner-scope change must still record fallback");
    assert!(result.reason.contains("owning project"));
    assert!(result.picked.is_empty(), "{result:#?}");
}

#[test]
fn missing_owner_identity_uses_framework_fallback() {
    let root = Path::new("/repo");
    let mut unknown = project(Some("unit"), setup(None));
    unknown.config = None;
    unknown.runner_project_arg = None;
    unknown.policy_name = None;
    unknown.scope = None;
    let result = selection(
        root,
        &[root.join("config/setup.ts")],
        &[],
        Some(&[unknown]),
        &discovered(),
        &HashSet::new(),
        10,
    )
    .expect("unknown ownership should use framework fallback");
    assert!(result.reason.contains("discovered Vitest tests"));
    assert_eq!(result.picked.len(), 2);
}

#[test]
fn unnamed_vitest_owner_uses_its_include_scope() {
    let root = Path::new("/repo");
    let mut unnamed = project(Some("unit"), setup(None));
    unnamed.runner_project_arg = None;
    unnamed.include = vec!["unit/**/*.test.ts".to_string()];
    let mut discovered = discovered();
    for targets in discovered.targets_by_path.values_mut() {
        targets[0].project = None;
    }

    let result = selection(
        root,
        &[root.join("config/setup.ts")],
        &[],
        Some(&[unnamed]),
        &discovered,
        &HashSet::new(),
        10,
    )
    .expect("an unnamed owner still has a project filter");
    assert_eq!(
        result
            .picked
            .iter()
            .map(|test| test.test_file.as_str())
            .collect::<Vec<_>>(),
        ["unit/a.test.ts"]
    );
}

#[test]
fn unnamed_vitest_owner_does_not_cross_select_an_overlapping_config() {
    let root = Path::new("/repo");
    let mut unnamed = project(Some("unit"), setup(None));
    unnamed.config = Some("vitest.unit.config.ts".to_string());
    unnamed.runner_project_arg = None;
    unnamed.include = vec!["unit/**/*.test.ts".to_string()];
    let mut discovered = discovered();
    for targets in discovered.targets_by_path.values_mut() {
        targets[0].project = None;
        targets[0].config = Some("vitest.other.config.ts".to_string());
    }

    let result = selection(
        root,
        &[root.join("config/setup.ts")],
        &[],
        Some(&[unnamed]),
        &discovered,
        &HashSet::new(),
        10,
    )
    .expect("the setup still has a known owner");
    assert!(
        result.picked.is_empty(),
        "wrong config target must not be selected"
    );
}

#[test]
fn warnings_name_the_config_field_project_and_location() {
    let root = Path::new("/repo");
    let warnings = warnings(root, Some(&[project(Some("unit"), setup(None))]));
    assert_eq!(warnings[0].r#type, "vitest-setup-dynamic");
    assert_eq!(warnings[0].file, "vitest.config.ts");
    assert!(warnings[0].message.contains("`setupFiles`"));
    assert!(warnings[0].message.contains("project `unit`"));
    assert!(warnings[0].message.contains("config/setup.ts"));
}

#[test]
fn unresolved_config_extends_emits_extends_fallback_diagnostic() {
    let root = Path::new("/repo");
    let mut extends_setup = setup(None);
    extends_setup.unresolved_config_extends = Some("./missing.config.ts".to_string());
    let project = project(Some("unit"), extends_setup);

    let warnings = warnings(root, Some(std::slice::from_ref(&project)));
    assert_eq!(warnings[0].r#type, "vitest-config-extends-unresolved");
    assert!(warnings[0].message.contains("./missing.config.ts"));

    let result = selection(
        root,
        &[root.join("config/setup.ts")],
        &[],
        Some(&[project]),
        &discovered(),
        &HashSet::new(),
        10,
    )
    .expect("unresolved extends change must trigger fallback");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].r#type, "test-config-fallback");
    assert!(result.diagnostics[0].message.contains("Vitest `extends`"));
    assert!(result.diagnostics[0]
        .message
        .contains("./missing.config.ts"));
    assert!(result.diagnostics[0]
        .message
        .contains("Use a relative path to a readable config file or inline the config object."));
}

#[test]
fn unresolved_setup_omits_fallback_diagnostic_when_all_owning_tests_are_used() {
    let root = Path::new("/repo");
    let used = HashSet::from(["unit/a.test.ts".to_string()]);
    let result = selection(
        root,
        &[root.join("config/setup.ts")],
        &[],
        Some(&[project(Some("unit"), setup(None))]),
        &discovered(),
        &used,
        10,
    )
    .expect("triggered fallback still records fallback state");
    assert!(result.picked.is_empty());
    assert!(result.diagnostics.is_empty(), "{result:#?}");
}

#[test]
fn apply_selection_creates_dependencies_group_and_merges_existing_entry() {
    let root = Path::new("/repo");
    let test_path = root.join("unit/a.test.ts");
    let mut used = HashSet::new();
    let mut selected_map = BTreeMap::from([(
        test_path.clone(),
        SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: "unit/a.test.ts".to_string(),
            confidence: no_mistakes_core::tests::Confidence::Medium,
            reasons: Vec::new(),
            targets: Vec::new(),
        },
    )]);
    let mut group_results = Vec::new();
    let mut fallback_reasons = Vec::new();
    let mut diagnostics = Vec::new();

    let projects = [project(Some("unit"), setup(None))];
    let discovered_tests = discovered();
    let inputs = VitestSetupFallbackInputs {
        framework: TestFramework::Vitest,
        root,
        changed_files: &[root.join("config/setup.ts")],
        deleted_files: &[],
        projects: Some(&projects),
        discovered: &discovered_tests,
        has_global_limit: true,
        all_test_count: 2,
    };
    let picked = apply_selection(
        &inputs,
        VitestSetupSelection {
            counted: &HashSet::new(),
            used: &mut used,
            selected_map: &mut selected_map,
            group_results: &mut group_results,
            fallback_reasons: &mut fallback_reasons,
        },
        &mut diagnostics,
        None,
        5,
    );

    assert_eq!(picked, Some(1));
    assert_eq!(group_results.len(), 1);
    assert_eq!(group_results[0].r#type, "dependencies");
    assert_eq!(group_results[0].selected, ["unit/a.test.ts"]);
    assert_eq!(group_results[0].remaining, 1);
    assert_eq!(group_results[0].limit, Some(5));
    assert_eq!(selected_map[&test_path].reasons.len(), 1);
    assert_eq!(diagnostics.len(), 1);
}
