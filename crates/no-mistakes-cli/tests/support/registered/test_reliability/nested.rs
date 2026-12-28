use super::{
    diagnostics_prepared, CheckFactPlan, Inputs, PathBuf, SourceDemand, PLAYWRIGHT_NO_SERIAL,
    TEST_NO_RETRIES,
};
use std::sync::Arc;

#[test]
fn nested_conditional_configure_options_carry_branch_choices_and_route_uncomparable() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-retries")
        .canonicalize()
        .unwrap();
    let root = fixture.join("fixture/configure-and-exports");
    let files = [
        "playwright/serial-const-literal-clean.config.ts",
        "tests/configure-nested-choice-clean.spec.ts",
        "tests/configure-nested-choice.spec.ts",
        "tests/configure-nested-uncomparable.spec.ts",
    ]
    .map(|rel| root.join(rel));
    let snapshot =
        no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let demand = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let plan = CheckFactPlan {
        test_reliability_paths: Arc::new(files.iter().map(|p| (p.clone(), demand)).collect()),
        ..Default::default()
    };
    let facts = no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.to_vec(),
        Vec::new(),
        plan,
        None,
        sources.clone(),
    );
    let run = |cfg: &str| {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&fixture.join(cfg))).unwrap();
        let (mut findings, mut advisories) = (Vec::new(), Vec::new());
        let inputs = |rule| {
            diagnostics_prepared(
                rule,
                &config,
                Inputs {
                    root: &root,
                    snapshot: &snapshot,
                    files: &files,
                    sources: &sources,
                    facts: Some(&facts),
                    session: None,
                },
                true,
            )
            .unwrap()
        };
        for rule in [PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES] {
            let batch = inputs(rule);
            findings.extend(batch.findings);
            advisories.extend(batch.advisories);
        }
        let map = |items: Vec<no_mistakes_rule_kernel::finding::RuleFinding>| {
            let mut out = items
                .into_iter()
                .map(|f| (f.file, f.line, f.rule, f.target))
                .collect::<Vec<_>>();
            out.sort();
            out
        };
        (map(findings), map(advisories))
    };
    let choice = "tests/configure-nested-choice.spec.ts";
    let uncomp = "tests/configure-nested-uncomparable.spec.ts";
    let ordinary = vec![
        (
            choice.to_string(),
            9,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("Playwright describe serial mode".to_string()),
        ),
        (
            choice.to_string(),
            10,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("Playwright describe serial mode".to_string()),
        ),
        (
            choice.to_string(),
            11,
            TEST_NO_RETRIES.to_string(),
            Some("Playwright retries".to_string()),
        ),
        (
            choice.to_string(),
            15,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("Playwright describe serial mode".to_string()),
        ),
    ];
    let unanalyzable = vec![
        (
            uncomp.to_string(),
            12,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            13,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            15,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            19,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            25,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            29,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            33,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            36,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            36,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            40,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            46,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            49,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            52,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            54,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            59,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            64,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            67,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            78,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            86,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            96,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            100,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            112,
            TEST_NO_RETRIES.to_string(),
            Some("unanalyzable".to_string()),
        ),
        (
            uncomp.to_string(),
            115,
            PLAYWRIGHT_NO_SERIAL.to_string(),
            Some("unanalyzable".to_string()),
        ),
    ];
    let (rep_f, rep_a) = run("configs/configure-and-exports.yml");
    let mut rep_exp = ordinary.clone();
    rep_exp.extend(unanalyzable.clone());
    assert_eq!(rep_f, rep_exp);
    assert!(rep_a.is_empty(), "{rep_a:?}");
    let (adv_f, adv_a) = run("configs/configure-and-exports-advise.yml");
    assert_eq!(adv_f, ordinary);
    assert_eq!(adv_a, unanalyzable);
    let (ign_f, ign_a) = run("configs/configure-and-exports-ignore.yml");
    assert_eq!(ign_f, ordinary);
    assert!(ign_a.is_empty(), "{ign_a:?}");
}
