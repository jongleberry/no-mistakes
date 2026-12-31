use super::*;
use no_mistakes_core::tests::{Confidence, ImpactReason, TestPlanGroupResult};
use no_mistakes_core::codebase::test_discovery::{discover_tests, TestRunner};

fn candidate(test_file: &str) -> SelectedTest {
    SelectedTest {
        kind: None,
        native_scope: Default::default(),
        test_file: test_file.to_string(),
        confidence: Confidence::Medium,
        reasons: vec![ImpactReason::new(
            "pnpm-lock.yaml".to_string(),
            vec!["lodash".to_string(), test_file.to_string()],
            vec!["import".to_string()],
            Vec::new(),
        )],
        targets: Vec::new(),
    }
}

fn seed_application<'a>(
    root: &'a Path,
    all_tests: &'a [PathBuf],
    discovered: &'a DiscoveredTests,
    global_config_fallback: bool,
    global_limit: usize,
    has_global_limit: bool,
) -> LockfileSeedApplication<'a> {
    LockfileSeedApplication {
        root,
        global_config_fallback,
        all_tests,
        global_limit,
        has_global_limit,
        discovered_tests: discovered,
    }
}

#[test]
fn untraceable_dependency_with_global_fallback_returns_full_suite_plan() {
    let root = Path::new("/repo");
    let all_tests = vec![root.join("a.test.ts"), root.join("b.test.ts")];
    let discovered = DiscoveredTests::default();
    let mut selected = BTreeMap::new();
    let mut used = HashSet::new();
    let mut groups = Vec::new();

    let result = apply_lockfile_seeds(
        LockfileSeedResult {
            candidates: Vec::new(),
            untraceable_dependencies: vec![UntraceableLockfileDependency {
                package_name: "typescript".to_string(),
                lockfile: "pnpm-lock.yaml".to_string(),
                unreached_files: Vec::new(),
            }],
        },
        seed_application(root, &all_tests, &discovered, true, 1, true),
        LockfileSeedSelection {
            selected_map: &mut selected,
            used: &mut used,
            group_results: &mut groups,
        },
    )
    .unwrap();

    let plan = result.unwrap();
    assert!(plan.fallback_triggered);
    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.groups[0].r#type, "dependencies");
    assert_eq!(plan.groups[0].limit, Some(1));
    assert!(plan
        .fallback_reason
        .unwrap()
        .contains("changed transitive dependency `typescript`"));
}

#[test]
fn native_untraceable_dependency_skips_global_fallback() {
    let root = Path::new("/repo");
    let all_tests = vec![root.join("tests/test_a.py"), root.join("tests/test_b.py")];
    let discovered = DiscoveredTests::default();
    let mut selected = BTreeMap::new();
    let mut used = HashSet::new();
    let mut groups = Vec::new();

    let result = apply_lockfile_seeds(
        LockfileSeedResult {
            candidates: Vec::new(),
            untraceable_dependencies: vec![UntraceableLockfileDependency {
                package_name: "lost-fern".to_string(),
                lockfile: "uv.lock".to_string(),
                unreached_files: Vec::new(),
            }],
        },
        seed_application(root, &all_tests, &discovered, true, 1, true),
        LockfileSeedSelection {
            selected_map: &mut selected,
            used: &mut used,
            group_results: &mut groups,
        },
    )
    .unwrap();

    assert!(result.is_none());
}

#[test]
fn new_seeds_respect_existing_dependencies_group_budget() {
    let root = Path::new("/repo");
    let all_tests = vec![
        root.join("existing.test.ts"),
        root.join("first.test.ts"),
        root.join("second.test.ts"),
    ];
    let discovered = DiscoveredTests::default();
    let mut selected = BTreeMap::new();
    let mut used = HashSet::new();
    let mut groups = vec![TestPlanGroupResult {
        truncation: None,
        r#type: "dependencies".to_string(),
        selected: vec!["existing.test.ts".to_string()],
        remaining: 0,
        limit: Some(2),
    }];

    let result = apply_lockfile_seeds(
        LockfileSeedResult {
            candidates: vec![candidate("first.test.ts"), candidate("second.test.ts")],
            untraceable_dependencies: Vec::new(),
        },
        seed_application(root, &all_tests, &discovered, false, 99, true),
        LockfileSeedSelection {
            selected_map: &mut selected,
            used: &mut used,
            group_results: &mut groups,
        },
    )
    .unwrap();

    assert!(result.is_none());
    assert_eq!(used, HashSet::from(["first.test.ts".to_string()]));
    assert_eq!(
        groups[0].selected,
        vec!["existing.test.ts", "first.test.ts"]
    );
    assert_eq!(groups[0].remaining, 2);
    let cut = groups[0].truncation.as_ref().unwrap();
    assert_eq!((cut.selected_count, cut.candidate_count), (2, 3));
    assert!(selected.contains_key(&root.join("first.test.ts")));
    assert!(!selected.contains_key(&root.join("second.test.ts")));
}

#[test]
fn new_seed_without_dependencies_group_creates_one() {
    let root = Path::new("/repo");
    let all_tests = vec![root.join("first.test.ts"), root.join("other.test.ts")];
    let discovered = DiscoveredTests::default();
    let mut selected = BTreeMap::new();
    let mut used = HashSet::new();
    let mut groups = Vec::new();

    let result = apply_lockfile_seeds(
        LockfileSeedResult {
            candidates: vec![candidate("first.test.ts")],
            untraceable_dependencies: Vec::new(),
        },
        seed_application(root, &all_tests, &discovered, false, 0, false),
        LockfileSeedSelection {
            selected_map: &mut selected,
            used: &mut used,
            group_results: &mut groups,
        },
    )
    .unwrap();

    assert!(result.is_none());
    assert_eq!(used, HashSet::from(["first.test.ts".to_string()]));
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].r#type, "dependencies");
    assert_eq!(groups[0].selected, vec!["first.test.ts"]);
    assert_eq!(groups[0].remaining, 1);
    assert_eq!(groups[0].limit, None);
}

#[test]
fn post_loop_seed_merges_into_used_targeted_test_at_zero_budget() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/target-scoped-triggers");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(fixture.path());
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let discovered = discover_tests(&root, &config, TestRunner::Vitest).unwrap();
    let test_path = root.join("src/shared.test.ts");
    let database_target = discovered.targets_by_path[&test_path]
        .iter()
        .find(|target| target.project.as_deref() == Some("database"))
        .unwrap()
        .clone();
    let self_reason = ImpactReason::new(
        "src/shared.test.ts".to_string(),
        vec!["src/shared.test.ts".to_string()],
        vec!["self".to_string()],
        Vec::new(),
    );
    let targeted_reason = ImpactReason::new(
        "migrations/001.sql".to_string(),
        vec![
            "migrations/001.sql".to_string(),
            "src/shared.test.ts".to_string(),
        ],
        vec!["configured-trigger".to_string()],
        Vec::new(),
    );
    let lockfile_reason = ImpactReason::new(
        "pnpm-lock.yaml".to_string(),
        vec!["lodash".to_string(), "src/shared.test.ts".to_string()],
        vec!["import".to_string()],
        Vec::new(),
    );
    let mut selected = BTreeMap::from([(
        test_path,
        SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: "src/shared.test.ts".to_string(),
            confidence: Confidence::High,
            reasons: vec![self_reason.clone(), targeted_reason.clone()],
            targets: vec![database_target],
        },
    )]);
    let mut used = HashSet::from(["src/shared.test.ts".to_string()]);
    let original_groups = vec![TestPlanGroupResult {
        truncation: None,
        r#type: "direct".to_string(),
        selected: vec!["src/shared.test.ts".to_string()],
        remaining: discovered.tests.len().saturating_sub(1),
        limit: Some(1),
    }];
    let mut groups = original_groups.clone();

    let result = apply_lockfile_seeds(
        LockfileSeedResult {
            candidates: vec![SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: "src/shared.test.ts".to_string(),
                confidence: Confidence::Medium,
                reasons: vec![lockfile_reason.clone()],
                targets: Vec::new(),
            }],
            untraceable_dependencies: Vec::new(),
        },
        LockfileSeedApplication {
            root: &root,
            global_config_fallback: false,
            all_tests: &discovered.tests,
            global_limit: 1,
            has_global_limit: true,
            discovered_tests: &discovered,
        },
        LockfileSeedSelection {
            selected_map: &mut selected,
            used: &mut used,
            group_results: &mut groups,
        },
    )
    .unwrap();

    assert!(result.is_none());
    assert_eq!(groups, original_groups);
    assert_eq!(used, HashSet::from(["src/shared.test.ts".to_string()]));
    let selected_test = selected.get_mut(&root.join("src/shared.test.ts")).unwrap();
    assert_eq!(
        selected_test.reasons,
        vec![self_reason, targeted_reason, lockfile_reason]
    );
    assert!(selected_test.targets.is_empty());
    let mut plan = no_mistakes_core::tests::TestPlan {
        changed_files: Vec::new(),
        selected_tests: vec![selected_test.clone()],
        groups,
        warnings: Vec::new(),
        fallback_triggered: false,
        fallback_reason: None,
        ..Default::default()
    };
    super::super::attach_targets(&mut plan, &root, &discovered);
    assert_eq!(
        plan.selected_tests[0]
            .targets
            .iter()
            .filter_map(|target| target.project.as_deref())
            .collect::<Vec<_>>(),
        vec!["database", "web"]
    );
}

#[test]
fn apply_lockfile_seeds_inserts_unused_candidate_into_selected_map() {
    let base = Path::new("/repo");
    let test_path = base.join("src").join("a.test.ts");
    let lockfile_reason = ImpactReason::new(
        "pnpm-lock.yaml".to_string(),
        vec!["lodash".to_string(), "src/a.test.ts".to_string()],
        vec!["import".to_string()],
        Vec::new(),
    );
    let mut selected = BTreeMap::new();
    let mut used = HashSet::new();
    let mut groups = Vec::new();
    let all_tests = vec![test_path.clone()];

    let discovered = DiscoveredTests::default();
    let result = apply_lockfile_seeds(
        LockfileSeedResult {
            candidates: vec![SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: "src/a.test.ts".to_string(),
                confidence: Confidence::Medium,
                reasons: vec![lockfile_reason],
                targets: Vec::new(),
            }],
            untraceable_dependencies: Vec::new(),
        },
        LockfileSeedApplication {
            root: base,
            global_config_fallback: false,
            all_tests: &all_tests,
            global_limit: 10,
            has_global_limit: false,
            discovered_tests: &discovered,
        },
        LockfileSeedSelection {
            selected_map: &mut selected,
            used: &mut used,
            group_results: &mut groups,
        },
    )
    .unwrap();

    assert!(result.is_none());
    assert!(used.contains("src/a.test.ts"));
    assert_eq!(
        selected.get(&test_path).map(|t| t.test_file.as_str()),
        Some("src/a.test.ts")
    );
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].selected, ["src/a.test.ts"]);
}

#[test]
fn merge_lockfile_seed_candidates_merges_into_already_used_selected_entry() {
    let base = Path::new("/repo");
    let test_path = base.join("src").join("a.test.ts");
    let self_reason = ImpactReason::new(
        "src/a.test.ts".to_string(),
        vec!["src/a.test.ts".to_string()],
        vec!["self".to_string()],
        Vec::new(),
    );
    let lockfile_reason = ImpactReason::new(
        "pnpm-lock.yaml".to_string(),
        vec!["lodash".to_string(), "src/a.test.ts".to_string()],
        vec!["import".to_string()],
        Vec::new(),
    );
    let target = no_mistakes_core::codebase::test_discovery::TestExecutionTarget {
        cwd: None,
        runner: "vitest".to_string(),
        config: None,
        workspace: false,
        project: Some("unit".to_string()),
        base_command: Vec::new(),
        runner_args: Vec::new(),
    };
    let mut selected = BTreeMap::from([(
        test_path.clone(),
        SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: "src/a.test.ts".to_string(),
            confidence: Confidence::High,
            reasons: vec![self_reason],
            targets: vec![target],
        },
    )]);
    let used = HashSet::from(["src/a.test.ts".to_string()]);
    let mut candidates = Vec::new();
    let seed_for_a = SelectedTest {
        kind: None,
        native_scope: Default::default(),
        test_file: "src/a.test.ts".to_string(),
        confidence: Confidence::Medium,
        reasons: vec![lockfile_reason],
        targets: Vec::new(),
    };

    merge_lockfile_seed_candidates(base, &[seed_for_a], &mut candidates, &used, &mut selected);

    assert!(candidates.is_empty());
    assert_eq!(selected[&test_path].reasons.len(), 2);
    assert!(selected[&test_path].targets.is_empty());
}

#[test]
fn walks_share_only_matching_ordered_starts_and_edge_kinds() {
    use no_mistakes_core::codebase::dependencies::graph::EdgeKind;
    use package_scope::ScopedImporterStart;

    let start = |a, b, edge| {
        ScopedImporterStart::Prefixed(vec![
            (NodeId::module("kit"), NodeId::file(a), edge),
            (NodeId::module("kit"), NodeId::file(b), EdgeKind::Import),
        ])
    };
    let starts = vec![
        vec![start("a.ts", "b.ts", EdgeKind::Import)],
        vec![start("b.ts", "a.ts", EdgeKind::Import)],
        vec![start("a.ts", "b.ts", EdgeKind::PackageDependency)],
        vec![start("a.ts", "c.ts", EdgeKind::Import)],
        vec![start("a.ts", "b.ts", EdgeKind::Import)],
    ];
    let mut walks = walks::Walks::new(&starts);
    let mut calls = 0;
    let mut hits = Vec::new();
    for (i, start) in starts.iter().flatten().enumerate() {
        let mut hit = walks.trace(start, || {
            calls += 1;
            candidate(&format!("{i}.test.ts"))
        });
        hit.retarget(&format!("workspace-{i}/package.json"));
        hits.push(hit);
    }
    assert_eq!(calls, 4);
    assert_eq!(hits[4].test_file, "0.test.ts");
    let first = &hits[0].reasons[0];
    let last = &hits[4].reasons[0];
    assert_eq!(first.changed_file, "workspace-0/package.json");
    assert_eq!(last.changed_file, "workspace-4/package.json");
    assert!(std::ptr::eq(&**first, &**last));
}
