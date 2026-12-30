use clap::Parser;
use std::path::Path;

#[derive(Parser)]
struct Args {
    #[command(flatten)]
    plan: no_mistakes_core::tests::PlanArgs,
}

#[test]
fn json_asset_namespace_walks_only_competing_unmasked_origins() {
    for (barrel, walks, fallback) in [
        ("wide-star", 0, false),
        ("split-star", 2, true),
        ("root-mask", 0, false),
    ] {
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/json-asset-bindings/review");
        let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        for (source, target) in [
            ("dynamic-reader", "reader.test"),
            (barrel, "helpers"),
            ("hidden-star", "masked"),
            ("open-star", "open"),
            ("first", "first"),
            ("second", "second"),
            ("third", "third"),
            ("fourth", "fourth"),
        ] {
            std::fs::copy(
                root.join(format!("{source}.txt")),
                root.join(format!("{target}.ts")),
            )
            .unwrap();
        }
        let mut args = Args::parse_from(["plan", "vitest"]).plan;
        args.diff = Some(root.join("phrases.diff"));
        args.root = root;
        no_mistakes_core::tests::json_assets::uses::binding::exports::reset_walk_counters();
        let plan = no_mistakes_core::tests::plan::detailed_plan(&args).unwrap();
        if barrel == "wide-star" {
            assert_eq!(
                no_mistakes_core::tests::json_assets::uses::binding::exports::star_edge_count(),
                4,
                "one resolution per leaf"
            );
        }
        assert_eq!(
            no_mistakes_core::tests::json_assets::uses::binding::exports::walk_count(),
            walks,
            "{barrel}: {plan:#?}"
        );
        assert_eq!(
            plan.selected_tests.len(),
            if fallback { 2 } else { 1 },
            "{barrel}"
        );
        assert_eq!(!plan.warnings.is_empty(), fallback, "{barrel}");
    }
}
