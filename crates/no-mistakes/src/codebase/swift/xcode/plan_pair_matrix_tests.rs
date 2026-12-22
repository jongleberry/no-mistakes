use super::collect_xcode_packages;
use super::tests::fixture_root;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::schema::{XcodeConfig, XcodeContainerConfig};

const PROJECT_STATES: &[(&str, &str, &str)] = &[
    ("complete", "ios/OnlyFast.xctestplan", "OnlyFast"),
    ("blank", "ios/BlankEntry.xctestplan", "BlankEntry"),
    (
        "unsupported",
        "ios/MixedUnresolved.xctestplan",
        "MixedUnresolved",
    ),
    ("absent", "ios/NoContainer.xctestplan", "NoContainer"),
    ("unreadable", "ios/Missing.xctestplan", "Missing"),
    ("malformed", "ios/Malformed.xctestplan", "Malformed"),
];

const WORKSPACE_STATES: &[(&str, &str, &str)] = &[
    ("complete", "ios/OnlyAlpha.xctestplan", "OnlyAlpha"),
    ("blank", "ios/BlankTarget.xctestplan", "BlankTarget"),
    (
        "unsupported",
        "ios/UnsupportedContainer.xctestplan",
        "UnsupportedContainer",
    ),
    (
        "absent",
        "ios/AbsentContainer.xctestplan",
        "AbsentContainer",
    ),
    ("unreadable", "ios/Missing.xctestplan", "Missing"),
    ("malformed", "ios/Malformed.xctestplan", "Malformed"),
];

#[test]
fn single_project_plan_state_pairs_never_infer_or_drop_tests() {
    let root = fixture_root("swift-xcode-plan-no-container");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);

    for (i, (label_a, path_a, name_a)) in PROJECT_STATES.iter().enumerate() {
        for (j, (label_b, path_b, name_b)) in PROJECT_STATES.iter().enumerate().skip(i) {
            let (p_b, n_b) = if i == j && *label_a == "complete" {
                ("ios/NoContainer.xctestplan", "NoContainer")
            } else if i == j {
                continue;
            } else {
                (*path_b, *name_b)
            };
            let res = collect_xcode_packages(
                &root,
                &all_files,
                &XcodeConfig {
                    projects: vec![XcodeContainerConfig {
                        path: "ios/App.xcodeproj".into(),
                        scheme: Some("App".into()),
                        test_plan: None,
                    }],
                    workspaces: Vec::new(),
                    test_plans: vec![(*path_a).into(), p_b.into()],
                },
                None,
            );
            let binding = &res.packages[0].xcode.as_ref().unwrap().bindings[0];
            assert!(
                binding.test_plan.is_none() && !binding.excludes_unlisted_targets,
                "pair ({label_a}, {label_b}) must not infer a plan: {binding:?}"
            );
            assert!(!binding.is_test_target_disabled("FastTests"));
            assert!(!binding.is_test_target_disabled("SlowTests"));
            assert!(
                res.diagnostics.iter().any(|d| d
                    .message
                    .contains("Multiple configured `.xctestplan` files")
                    && d.message.contains(name_a)
                    && d.message.contains(n_b)),
                "pair ({label_a}, {label_b}) must report competing plans {name_a}, {n_b}: {:?}",
                res.diagnostics
            );
        }
    }
}

#[test]
fn workspace_plan_state_pairs_never_infer_or_drop_tests() {
    let root = fixture_root("swift-xcode-workspace-inferred-plan");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);

    for (i, (label_a, path_a, name_a)) in WORKSPACE_STATES.iter().enumerate() {
        for (j, (label_b, path_b, name_b)) in WORKSPACE_STATES.iter().enumerate().skip(i) {
            let (p_b, n_b) = if i == j && *label_a == "complete" {
                ("ios/OnlyBeta.xctestplan", "OnlyBeta")
            } else if i == j {
                continue;
            } else {
                (*path_b, *name_b)
            };
            let res = collect_xcode_packages(
                &root,
                &all_files,
                &XcodeConfig {
                    projects: Vec::new(),
                    workspaces: vec![XcodeContainerConfig {
                        path: "ios/Suite.xcworkspace".into(),
                        scheme: Some("Suite".into()),
                        test_plan: None,
                    }],
                    test_plans: vec![(*path_a).into(), p_b.into()],
                },
                None,
            );
            for pkg in &res.packages {
                let binding = &pkg.xcode.as_ref().unwrap().bindings[0];
                assert!(
                    binding.test_plan.is_none() && !binding.excludes_unlisted_targets,
                    "workspace pair ({label_a}, {label_b}) must not infer: {binding:?}"
                );
                for target_name in pkg.targets.keys() {
                    assert!(!binding.is_test_target_disabled(target_name));
                }
            }
            assert!(
                res.diagnostics.iter().any(|d| d
                    .message
                    .contains("Multiple configured `.xctestplan` files")
                    && d.message.contains(name_a)
                    && d.message.contains(n_b)),
                "workspace pair ({label_a}, {label_b}) must report {name_a}, {n_b}: {:?}",
                res.diagnostics
            );
        }
    }
}
