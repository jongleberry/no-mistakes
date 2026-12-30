use super::*;
use no_mistakes_core::tests::{Confidence, ImpactReason, ResourceCallSite, SelectedTest, Warning};

#[test]
fn plan_backed_why_preserves_resource_edge_detail() {
    let plan = TestPlan {
        changed_files: Vec::new(),
        selected_tests: vec![SelectedTest {
            kind: None,
            native_scope: Default::default(),
            test_file: "src/load.test.ts".to_string(),
            confidence: Confidence::High,
            targets: Vec::new(),
            reasons: vec![ImpactReason::new(
                "resources/schema.sql".to_string(),
                vec![
                    "resources/schema.sql".to_string(),
                    "src/load.ts".to_string(),
                    "src/load.test.ts".to_string(),
                ],
                vec!["resource".to_string(), "dependency".to_string()],
                vec![
                    Some(ImpactEdgeDetail::Resource {
                        consumer_file: "src/load.ts".to_string(),
                        call_sites: vec![ResourceCallSite {
                            call_kind: "read-file-sync".to_string(),
                            line: 5,
                        }],
                    }),
                    None,
                ],
            )],
        }],
        groups: Vec::new(),
        warnings: Vec::<Warning>::new(),
        fallback_triggered: false,
        fallback_reason: None,
        ..Default::default()
    };
    let result = steps_from_plan(&plan, "src/load.test.ts", None);
    let steps = result.get("resources/schema.sql").unwrap();
    assert!(matches!(
        steps[0].detail,
        Some(ImpactEdgeDetail::Resource { ref call_sites, .. })
            if call_sites == &[ResourceCallSite {
                call_kind: "read-file-sync".to_string(),
                line: 5,
            }]
    ));
    assert_eq!(steps[1].detail, None);
}

#[test]
fn live_why_evaluates_each_dotnet_project_once() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/dotnet-mixed-why");
    // One worker, so the thread-scoped observer sees every MSBuild launch.
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let (error, work) = pool.install(|| {
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(observer.clone());
        let error = why_steps(&no_mistakes_core::tests::WhyArgs {
            test: "broken/widget.test.ts".into(),
            framework: None,
            root,
            config: None,
            tsconfig: None,
            changed: Some("web/bar.ts".into()),
            plan: None,
            format: no_mistakes_core::tests::WhyFormat::Json,
        })
        .unwrap_err();
        (error.to_string(), observer.snapshot().work)
    });
    assert!(error.contains("broken/Broken.csproj"), "{error}");
    // Three configured projects: broken, healthy and linked.
    assert_eq!(work.get("msbuild.launches"), Some(&3), "{work:?}");
}

#[test]
fn live_why_explains_configured_vitest_selection() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/runner-isolation"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let why = why_steps(&no_mistakes_core::tests::WhyArgs {
        framework: None,
        root: root.clone(),
        config: None,
        tsconfig: None,
        test: root.join("tests/unit.test.mts"),
        changed: Some(root.join("src/unit.ts")),
        plan: None,
        format: no_mistakes_core::tests::WhyFormat::Text,
    })
    .unwrap();
    assert!(
        why.values().all(|steps| !steps.is_empty()) && !why.is_empty(),
        "tests why must explain the configured Vitest selection"
    );
}
