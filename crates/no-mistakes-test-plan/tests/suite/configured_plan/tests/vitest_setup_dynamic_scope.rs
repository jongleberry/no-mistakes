use super::*;

fn fixture(name: &str) -> (tempfile::TempDir, PathBuf) {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(name),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    (fixture, root)
}

fn selected_files(plan: &no_mistakes_core::tests::TestPlan) -> Vec<String> {
    let mut files = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.clone())
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn plan_for(name: &str, changed: &str) -> no_mistakes_core::tests::TestPlan {
    let (_fixture, root) = fixture(name);
    no_mistakes_core::tests::plan::detailed_plan(&vitest_setup_args(
        root.clone(),
        vec![root.join(changed)],
    ))
    .unwrap()
}

fn warning_names_setup_declaration(plan: &no_mistakes_core::tests::TestPlan, project: &str) {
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
            Some(&Some(
                no_mistakes_core::tests::ImpactEdgeDetail::VitestSetup {
                    field: "runner".to_owned(),
                }
            ))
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
        // The sibling explicitly imports a package named "default" that is absent.
        assert!(!plan.fallback_triggered, "{plan:#?}");
        assert_eq!(plan.warnings.len(), 1, "{plan:#?}");
        let warning = &plan.warnings[0];
        assert_eq!(warning.r#type, "vitest-setup-unresolved");
        assert!(warning.message.contains("`runner`") && warning.message.contains("`default`"));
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

#[test]
fn conditional_module_spreads_warn_only_for_unsettled_options() {
    let plan = plan_for("vitest-runner-spread", "guard.mts");
    assert_eq!(selected_files(&plan), ["a.test.mts"], "{plan:#?}");
    assert!(plan.fallback_triggered);
    let dynamic: Vec<_> = plan
        .warnings
        .iter()
        .filter(|warning| warning.r#type == "vitest-setup-dynamic")
        .collect();
    assert_eq!(dynamic.len(), 3, "{plan:#?}");
    for field in ["runner", "environment", "snapshotEnvironment"] {
        assert!(
            dynamic
                .iter()
                .any(|warning| warning.message.contains(&format!("`{field}`"))
                    && warning.message.contains("owner")),
            "{plan:#?}"
        );
    }
    let plan = plan_for("vitest-runner-spread", "other.mts");
    assert_eq!(selected_files(&plan), ["a.test.mts", "b.test.mts"]);
}

#[test]
fn runner_package_names_select_their_own_projects() {
    for name in ["vitest", "test", "benchmark", "default"] {
        let plan = plan_for("vitest-runner-names", &format!("packages/{name}/index.mts"));
        assert_eq!(
            selected_files(&plan),
            [format!("{name}.test.mts")],
            "{plan:#?}"
        );
        assert!(plan.warnings.is_empty() && !plan.fallback_triggered);
    }
}

#[test]
fn unknown_extends_keeps_possible_root_dependencies_but_false_does_not() {
    for changed in ["guard.mts", "setup.mts", "global.mts"] {
        let plan = plan_for("vitest-runner-extends", changed);
        assert_eq!(selected_files(&plan), ["a.test.mts"], "{plan:#?}");
        assert!(plan.warnings.is_empty() && !plan.fallback_triggered);
    }
}

#[test]
fn conditional_module_writes_keep_local_and_possible_inherited_values() {
    let all = [
        "pkg/local.test.mts",
        "pkg/maybe.test.mts",
        "pkg/parent.test.mts",
    ];
    for spread in ["and", "ternary", "call", "known", "later"] {
        let fixture = format!("vitest-module-{spread}");
        for field in ["runner", "environment", "snapshotEnvironment"] {
            let conditional = matches!(spread, "and" | "ternary" | "call");
            for (prefix, expected) in [
                ("early-", if conditional { &all[..1] } else { &[] }),
                ("root-", if conditional { &all[1..] } else { &[] }),
                ("pkg/ci-", if spread == "later" { &[] } else { &all[..] }),
                ("last-", &all[..]),
            ] {
                if prefix == "last-" && spread != "later" {
                    continue;
                }
                let changed = format!("{prefix}{field}.mts");
                let plan = plan_for(&fixture, &changed);
                assert_eq!(
                    selected_files(&plan),
                    expected,
                    "{fixture} {changed}: {plan:#?}"
                );
            }
        }
    }
}

#[test]
fn conditional_runner_keeps_the_config_relative_candidate_outside_the_project() {
    let plan = plan_for("vitest-spread-root", "root.mts");
    assert_eq!(selected_files(&plan), ["pkg/parent.test.mts"], "{plan:#?}");
}

#[test]
fn conditional_spread_tracks_module_literals_outside_the_project() {
    assert!(selected_files(&plan_for("vitest-spread-root", "builtin.mts")).is_empty());
    for module in [
        "guard.mts",
        "env.mts",
        "snapshot.mts",
        "custom.mts",
        "asserted.mts",
        "nested-ci.mts",
        "nested-local.mts",
    ] {
        let plan = plan_for("vitest-spread-root", module);
        assert_eq!(selected_files(&plan), ["pkg/parent.test.mts"], "{plan:#?}");
    }
}
