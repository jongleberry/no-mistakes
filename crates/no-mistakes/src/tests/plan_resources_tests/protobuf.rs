// no-mistakes-disable-file test-correspondence: end-to-end Jest plans exercise protobuf reads from no-mistakes-ts-analysis/src/ts_resources/visitor_proto.rs
#[test]
fn jest_plan_tracks_runtime_contracts_and_inline_node_launches() {
    use crate::tests::TestFramework;
    for (case, changed) in [
        ("proto-loader", "hero.proto"),
        ("protobufjs", "hero.proto"),
        ("include-dirs", "protos/hero.proto"),
        ("inline-launch", "worker.js"),
    ] {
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
            no_mistakes_invocation::RepoPath::resolve_os_path(&root, changed),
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
        let expected = if case == "inline-launch" {
            vec![("module-url", 3), ("module-url", 4)]
        } else {
            vec![("read-file-sync", 3)]
        };
        assert_eq!(
            call_sites
                .iter()
                .map(|site| (site.call_kind.as_str(), site.line))
                .collect::<Vec<_>>(),
            expected,
            "{case}"
        );
        if case == "include-dirs" {
            args.changed_file = vec![root.join("hero.proto")];
            let decoy = generate_plan(&args).unwrap();
            assert!(
                decoy.selected_tests.is_empty(),
                "root decoy must not select the loader"
            );
        }
    }
}
