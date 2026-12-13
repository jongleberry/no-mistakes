use clap::Parser;
use std::path::Path;

#[derive(Parser)]
struct Args {
    #[command(flatten)]
    plan: crate::tests::PlanArgs,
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
        let fixture = crate::test_support::materialize_saved_fixture(&source);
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
        super::WALKS.set(0);
        super::STAR_EDGES.set(0);
        let plan = crate::tests::plan::generate_plan(&args).unwrap();
        if barrel == "wide-star" {
            assert_eq!(super::STAR_EDGES.get(), 4, "one resolution per leaf");
        }
        assert_eq!(super::WALKS.get(), walks, "{barrel}: {plan:#?}");
        assert_eq!(
            plan.selected_tests.len(),
            if fallback { 2 } else { 1 },
            "{barrel}"
        );
        assert_eq!(!plan.warnings.is_empty(), fallback, "{barrel}");
    }
}
