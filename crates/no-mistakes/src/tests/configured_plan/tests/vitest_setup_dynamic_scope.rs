use super::*;

fn fixture(name: &str) -> (tempfile::TempDir, PathBuf) {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(name),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    (fixture, root)
}

fn selected_files(plan: &crate::tests::TestPlan) -> Vec<String> {
    let mut files = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.clone())
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn plan_for(name: &str, changed: &str) -> crate::tests::TestPlan {
    let (_fixture, root) = fixture(name);
    crate::tests::plan::generate_plan(&vitest_setup_args(root.clone(), vec![root.join(changed)]))
        .unwrap()
}

fn warning_names_setup_declaration(plan: &crate::tests::TestPlan, project: &str) {
    assert!(
        plan.warnings.iter().any(|warning| {
            warning.r#type == "vitest-setup-dynamic"
                && warning.file == "vitest.config.ts"
                && warning.message.contains("setupFiles")
                && warning.message.contains(project)
                && warning.message.contains("vitest.config.ts")
        }),
        "{plan:#?}"
    );
}

#[test]
fn known_owner_dynamic_setup_files_select_only_that_owner() {
    let plan = plan_for("vitest-dynamic-setup-scope/known-owner", "owner/source.ts");
    assert_eq!(selected_files(&plan), ["owner/owner.test.ts"]);
    assert!(plan.fallback_triggered, "{plan:#?}");
    assert!(plan.fallback_reason.as_deref().is_some_and(|reason| {
        reason.contains("owning project") && !reason.contains("discovered Vitest tests")
    }));
    warning_names_setup_declaration(&plan, "owner");
}

#[test]
fn unknown_owner_dynamic_setup_files_select_the_vitest_framework_set() {
    // A parsed root project keeps its config path and scope, so the reason
    // stays owner-scoped. That owner's include is the discovered Vitest set.
    let plan = plan_for("vitest-dynamic-setup-scope/unknown-owner", "unit/source.ts");
    assert_eq!(selected_files(&plan), ["unit/a.test.ts", "unit/b.test.ts"]);
    assert!(plan.fallback_triggered, "{plan:#?}");
    assert_eq!(
        plan.fallback_reason.as_deref(),
        Some(
            "Vitest setup dependencies could not be resolved statically; selected owning project tests"
        ),
        "{plan:#?}"
    );
    warning_names_setup_declaration(&plan, "default");
}

#[test]
fn project_runner_and_its_base_select_only_the_owner() {
    for changed in ["guard.mts", "base.mts"] {
        let plan = plan_for("vitest-project-runner", changed);
        assert_eq!(selected_files(&plan), ["a.test.mts"], "{plan:#?}");
        let reason = &plan.selected_tests[0].reasons[0];
        assert_eq!(
            reason.via_details.last(),
            Some(&Some(crate::tests::ImpactEdgeDetail::VitestSetup {
                field: "runner".to_owned(),
            }))
        );
        assert!(
            !plan.fallback_triggered && plan.warnings.is_empty(),
            "{plan:#?}"
        );
    }
}

#[test]
fn inherited_package_runner_and_environments_respect_scalar_overrides() {
    for changed in ["packages/guard/index.mts", "custom.mts", "snapshot.mts"] {
        let plan = plan_for("vitest-inherited-runner", changed);
        assert_eq!(selected_files(&plan), ["a.test.mts"], "{plan:#?}");
        assert!(
            !plan.fallback_triggered && plan.warnings.is_empty(),
            "{plan:#?}"
        );
    }
    let plan = plan_for("vitest-inherited-runner", "other.mts");
    assert_eq!(selected_files(&plan), ["b.test.mts"]);
}

#[test]
fn dynamic_runner_warns_and_selects_only_the_owner() {
    let plan = plan_for("vitest-dynamic-runner", "candidate.mts");
    assert_eq!(selected_files(&plan), ["a.test.mts"], "{plan:#?}");
    assert!(plan.fallback_triggered);
    assert!(plan
        .warnings
        .iter()
        .any(|warning| warning.r#type == "vitest-setup-dynamic"
            && warning.message.contains("runner")
            && warning.message.contains("guarded")));
}

#[test]
fn project_runner_json_and_named_environment_use_the_same_setup_edges() {
    for changed in ["guard.mts", "packages/env/index.mts"] {
        let plan = plan_for("vitest-json-runner", changed);
        assert_eq!(selected_files(&plan), ["a.test.mts"], "{plan:#?}");
        assert!(
            plan.warnings.is_empty() && !plan.fallback_triggered,
            "{plan:#?}"
        );
    }
}

#[test]
fn project_runner_accessor_uses_a_scalar_rewrite() {
    let plan = plan_for("vitest-accessor-runner", "candidate.mts");
    assert_eq!(selected_files(&plan), ["a.test.mts"], "{plan:#?}");
    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.message.contains("runner")
                && warning.message.contains("literal, resolvable module path")),
        "{plan:#?}"
    );
}
