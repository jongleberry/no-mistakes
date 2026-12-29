// no-mistakes-disable-file test-correspondence: end-to-end Jest plans exercise protobuf reads from no-mistakes-ts-analysis/src/ts_resources/visitor_proto.rs
#[test]
fn jest_plan_selects_tests_reading_protobuf_contracts_at_runtime() {
    use crate::tests::TestFramework;
    for case in ["proto-loader", "protobufjs"] {
        let source = no_mistakes::codebase::ts_resolver::normalize_path(
            &no_mistakes_invocation::RepoPath::resolve_os_path(
                Path::new(env!("CARGO_MANIFEST_DIR")),
                &format!("../../fixtures/test-plan/protobuf-runtime-reads/{case}"),
            ),
        );
        let fixture = crate::test_support::materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        let mut args = resource_plan_args(
            &root,
            no_mistakes_invocation::RepoPath::resolve_os_path(&root, "hero.proto"),
        );
        args.framework = Some(TestFramework::Jest);
        let plan = generate_plan(&args).unwrap();

        assert_eq!(
            plan.selected_tests
                .iter()
                .map(|test| test.test_file.as_str())
                .collect::<Vec<_>>(),
            ["hero.test.js"],
            "{case}"
        );
        assert!(plan.unaccounted_changed_files.is_empty(), "{case}");
        assert!(!plan.fallback_triggered, "{case}");
        assert!(plan.warnings.is_empty(), "{case}");
        let reason = &plan.selected_tests[0].reasons[0];
        assert_eq!(reason.via, ["resource"], "{case}");
        let Some(Some(ImpactEdgeDetail::Resource {
            consumer_file,
            call_sites,
        })) = reason.via_details.first()
        else {
            panic!("{case}: expected resource call-site provenance");
        };
        assert_eq!(consumer_file, "hero.test.js", "{case}");
        assert_eq!(
            call_sites,
            &[ResourceCallSite {
                call_kind: "read-file-sync".to_string(),
                line: 3,
            }],
            "{case}"
        );
    }
}
