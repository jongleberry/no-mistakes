use super::*;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use crate::tests::{PlanArgs, TestFramework};
use std::collections::BTreeSet;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/package-manifest-diff")
            .join(name),
    )
    .unwrap()
}

#[test]
fn classifies_supported_dependency_maps_without_hiding_mixed_configuration() {
    let base = fixture("base.json");
    assert_eq!(
        classify_change(&base, &fixture("dependencies.json")),
        Ok(PackageManifestChange::DependencyOnly(BTreeSet::from([
            "alpha".to_string(),
            "dev".to_string(),
            "optional".to_string(),
            "peer".to_string(),
        ])))
    );
    let changed_names = BTreeSet::from([
        "alpha".to_string(),
        "dev".to_string(),
        "optional".to_string(),
        "peer".to_string(),
    ]);
    assert_eq!(
        classify_change(&base, &fixture("empty.json")),
        Ok(PackageManifestChange::DependencyOnly(changed_names.clone()))
    );
    assert_eq!(
        classify_change(&fixture("empty.json"), &base),
        Ok(PackageManifestChange::DependencyOnly(changed_names))
    );
    assert_eq!(
        classify_change(&base, &fixture("formatting.json")),
        Ok(PackageManifestChange::FormattingOnly)
    );
    assert_eq!(
        classify_change(&base, &fixture("mixed.json")),
        Ok(PackageManifestChange::Resolution {
            previous_name: Some("fixture".to_owned()),
            main_only: false,
        })
    );
    assert_eq!(
        classify_change(&base, &fixture("package-manager.json")),
        Ok(PackageManifestChange::Broad)
    );
    assert_eq!(
        classify_change(&base, &fixture("peer-meta.json")),
        Ok(PackageManifestChange::Broad)
    );
    assert_eq!(classify_change(&base, &fixture("malformed.json")), Err(()));
    assert_eq!(
        classify_change(&base, r#"{"name":"fixture","dependencies":"invalid"}"#),
        Err(())
    );
    assert_eq!(
        classify_change(r#"{"name":"fixture","dependencies":"invalid"}"#, &base),
        Err(())
    );
    assert_eq!(
        classify_change(&base, r#"{"name":"fixture","dependencies":{"alpha":1}}"#),
        Err(())
    );
    assert_eq!(
        classify_change(r#"{"name":"fixture","dependencies":{"alpha":1}}"#, &base),
        Err(())
    );
}

fn plan(change: Option<&str>, base: Option<&str>, fallback: bool) -> crate::tests::TestPlan {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-plan/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    if let Some(change) = change {
        std::fs::copy(root.join("changes").join(change), root.join("package.json")).unwrap();
    } else {
        std::fs::remove_file(root.join("package.json")).unwrap();
    }
    crate::tests::plan::detailed_plan(&plan_args(
        &root,
        vec![root.join("package.json")],
        base,
        fallback,
    ))
    .unwrap()
}

fn plan_args(
    root: &Path,
    changed_file: Vec<PathBuf>,
    base: Option<&str>,
    fallback: bool,
) -> PlanArgs {
    PlanArgs {
        framework: Some(TestFramework::Vitest),
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: base.map(str::to_string),
        head: None,
        from_git_diff: None,
        changed_file,
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "prePush".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: Some(fallback),
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
    }
}

fn group<'a>(plan: &'a crate::tests::TestPlan, kind: &str) -> Option<&'a [String]> {
    plan.groups
        .iter()
        .find(|group| group.r#type == kind)
        .map(|group| group.selected.as_slice())
}

#[test]
fn dependency_only_manifest_is_causal_before_the_safety_sample() {
    let plan = plan(Some("dependencies.json"), Some("HEAD"), true);
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert_eq!(
        group(&plan, "dependencies"),
        Some(&["alpha.test.ts".to_string()][..])
    );
    assert_eq!(group(&plan, "sample").map(<[String]>::len), Some(1));
    assert!(plan.groups[0].truncation.is_none());
    let sample = plan.groups[1].truncation.as_ref().unwrap();
    assert_eq!((sample.selected_count, sample.candidate_count), (1, 4));
    let warnings: BTreeSet<_> = plan
        .warnings
        .iter()
        .map(|warning| (warning.r#type.as_str(), warning.file.as_str()))
        .collect();
    assert_eq!(
        warnings,
        BTreeSet::from([
            ("test-plan-group-truncated", "vitest.groups[1]"),
            ("vitest-substring-filter", "alpha.test.ts"),
        ])
    );
}

#[test]
fn resolution_changes_warn_and_respect_global_fallback() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/quarry-resolution");
    for (edit, path) in [
        ("name.json", "pods/fog/package.json"),
        ("exports.json", "pods/fog/package.json"),
        ("workspaces.json", "package.json"),
    ] {
        let fixture = materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        git_init(&root);
        git_commit_all(&root, "base");
        let manifest = root.join(path);
        let generate = |framework, fallback| {
            let mut args = plan_args(&root, vec![manifest.clone()], Some("HEAD"), fallback);
            args.framework = framework;
            crate::tests::plan::detailed_plan(&args).unwrap()
        };
        let frameworks = [None, Some(TestFramework::Vitest)];
        for framework in frameworks {
            let clean = generate(framework, false);
            assert!(clean.warnings.is_empty());
            assert!(clean.selected_tests.is_empty());
        }
        std::fs::copy(root.join("changes").join(edit), &manifest).unwrap();
        for framework in frameworks {
            let plan = generate(framework, false);
            assert!(!plan.fallback_triggered);
            if path == "pods/fog/package.json" {
                let selected = |file: &str| plan.selected_tests.iter().any(|t| t.test_file == file);
                assert!(selected("src/hue.test.ts"));
                assert!(selected("src/colors.test.ts"));
                if edit == "name.json" {
                    assert!(selected("src/petal.test.ts"));
                }
                assert!(!selected("src/clean.test.ts"));
            }
            assert!(plan.warnings.iter().any(|warning| {
                warning.r#type == "package-resolution-changed" && warning.file == path
            }));
            let expanded = generate(framework, true);
            assert!(expanded.fallback_triggered);
            assert!(expanded
                .selected_tests
                .iter()
                .any(|test| test.test_file == "src/hue.test.ts"));
        }
    }
}

#[test]
fn manifest_and_lockfile_changes_merge_reasons_for_the_same_package() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-plan/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(
        root.join("changes/dependencies.json"),
        root.join("package.json"),
    )
    .unwrap();
    std::fs::copy(
        root.join("changes/pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();
    let plan = crate::tests::plan::generate_plan(&plan_args(
        &root,
        vec![root.join("package.json"), root.join("pnpm-lock.yaml")],
        Some("HEAD"),
        false,
    ))
    .unwrap();
    assert_eq!(
        group(&plan, "dependencies"),
        Some(&["alpha.test.ts".to_string()][..])
    );
    let alpha = plan
        .selected_tests
        .iter()
        .find(|test| test.test_file == "alpha.test.ts")
        .unwrap();
    let changed_files: BTreeSet<_> = alpha
        .reasons
        .iter()
        .map(|reason| reason.changed_file.as_str())
        .collect();
    assert_eq!(
        changed_files,
        BTreeSet::from(["package.json", "pnpm-lock.yaml"])
    );
}

#[test]
fn workspace_manifest_dependency_delta_does_not_cross_seed_same_package_consumers() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-plan/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    let manifest = root.join("workspaces/a/package.json");
    std::fs::copy(root.join("changes/workspace-a-package.json"), &manifest).unwrap();
    let plan =
        crate::tests::plan::detailed_plan(&plan_args(&root, vec![manifest], Some("HEAD"), false))
            .unwrap();
    assert_eq!(
        group(&plan, "dependencies"),
        Some(
            &[
                "workspaces/a/alpha.test.ts".to_string(),
                "workspaces/b/alpha.test.ts".to_string(),
            ][..]
        ),
        "{plan:#?}"
    );
}

#[test]
fn malformed_and_baseline_less_manifests_warn_and_obey_fallback_policy() {
    for (change, base, warning_type) in [
        (
            Some("malformed.json"),
            Some("HEAD"),
            "package-manifest-malformed",
        ),
        (
            Some("dependencies.json"),
            None,
            "package-manifest-no-baseline",
        ),
        (
            Some("dependencies.json"),
            Some("missing-base-ref"),
            "package-manifest-no-baseline",
        ),
    ] {
        let targeted = plan(change, base, false);
        assert!(!targeted.fallback_triggered, "{targeted:#?}");
        assert_eq!(
            group(&targeted, "dependencies"),
            Some(&[][..]),
            "{targeted:#?}"
        );
        assert_eq!(group(&targeted, "sample").map(<[String]>::len), Some(1));
        assert!(
            targeted
                .warnings
                .iter()
                .any(|warning| warning.r#type == warning_type),
            "{targeted:#?}"
        );

        let fallback = plan(change, base, true);
        assert!(fallback.fallback_triggered, "{fallback:#?}");
        assert_eq!(fallback.selected_tests.len(), 5, "{fallback:#?}");
        assert!(
            fallback
                .warnings
                .iter()
                .any(|warning| warning.r#type == warning_type),
            "{fallback:#?}"
        );
    }

    let deleted_with_base = plan(None, Some("HEAD"), true);
    assert!(
        deleted_with_base.fallback_triggered,
        "{deleted_with_base:#?}"
    );
    assert!(
        !deleted_with_base
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{deleted_with_base:#?}"
    );
    assert!(
        serde_json::to_value(&deleted_with_base)
            .unwrap()
            .get("incomplete")
            .is_none(),
        "{deleted_with_base:#?}"
    );
}

#[test]
fn formatting_is_ignored_while_mixed_configuration_remains_broad() {
    let formatting = plan(Some("formatting.json"), Some("HEAD"), true);
    assert!(!formatting.fallback_triggered, "{formatting:#?}");
    assert_eq!(group(&formatting, "dependencies"), Some(&[][..]));
    assert_eq!(group(&formatting, "sample").map(<[String]>::len), Some(1));

    let mixed = plan(Some("mixed.json"), Some("HEAD"), true);
    assert!(mixed.fallback_triggered, "{mixed:#?}");
    assert_eq!(mixed.selected_tests.len(), 5, "{mixed:#?}");
}

#[test]
fn malformed_pnpm_lockfile_warns_and_obeys_fallback_policy() {
    for (change, warning_type) in [
        ("malformed-pnpm-lock.yaml", "lockfile-pnpm-malformed"),
        (
            "unsupported-pnpm-lock.yaml",
            "lockfile-pnpm-unsupported-schema",
        ),
    ] {
        for fallback in [false, true] {
            let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/test-plan/package-manifest-plan/fixture");
            let fixture = materialize_saved_fixture(&source);
            let root = fixture.path().canonicalize().unwrap();
            git_init(&root);
            git_commit_all(&root, "base");
            let lockfile = root.join("pnpm-lock.yaml");
            std::fs::copy(root.join("changes").join(change), &lockfile).unwrap();
            let plan = crate::tests::plan::detailed_plan(&plan_args(
                &root,
                vec![lockfile],
                Some("HEAD"),
                fallback,
            ))
            .unwrap();
            assert_eq!(plan.fallback_triggered, fallback, "{plan:#?}");
            assert!(plan
                .warnings
                .iter()
                .any(|warning| warning.r#type == warning_type));
            if fallback {
                assert_eq!(plan.selected_tests.len(), 5, "{plan:#?}");
            } else {
                assert_eq!(group(&plan, "dependencies"), Some(&[][..]), "{plan:#?}");
            }
        }
    }
}

#[test]
fn pnpm_workspace_catalog_override_and_patch_changes_remain_broad() {
    for fallback in [false, true] {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/package-manifest-plan/fixture");
        let fixture = materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        git_init(&root);
        git_commit_all(&root, "base");
        let workspace = root.join("pnpm-workspace.yaml");
        std::fs::copy(root.join("changes/pnpm-workspace-broad.yaml"), &workspace).unwrap();
        let plan = crate::tests::plan::detailed_plan(&plan_args(
            &root,
            vec![workspace],
            Some("HEAD"),
            fallback,
        ))
        .unwrap();

        assert_eq!(plan.fallback_triggered, fallback, "{plan:#?}");
        if fallback {
            assert_eq!(plan.selected_tests.len(), 5, "{plan:#?}");
        }
    }
}

#[test]
fn directory_projection_reuses_graph_importer_selections() {
    use crate::tests::prepared_plan::PreparedTestPlanRequest;
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/mallow-directory");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let args = plan_args(&root, vec![root.join("petal/package.json")], None, false);
    let request = PreparedTestPlanRequest::prepare(&args).unwrap();
    request.graph().unwrap();
    let mapping = request
        .package_manifest_analysis
        .directory_resolver(&request.tsconfig_catalog)
        .unwrap();
    let before = mapping.importer_selection_build_count();
    assert!(before > 0);
    for file in [
        "alias.test.ts",
        "inherited/leaf.test.ts",
        "nested/leaf.test.ts",
    ] {
        assert!(
            mapping
                .cached_importer_selection(&root.join(file))
                .is_some(),
            "{file}"
        );
    }
    let plan = crate::tests::plan::generate_plan_with_prepared(&args, &request, None).unwrap();
    assert!(plan
        .selected_tests
        .iter()
        .any(|test| test.test_file == "alias.test.ts"));
    assert_eq!(mapping.importer_selection_build_count(), before);
}
