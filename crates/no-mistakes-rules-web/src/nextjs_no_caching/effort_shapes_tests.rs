use super::effort_tests::effort_fixture;
use super::tests::config;
use super::{diagnostics_with_facts_for_aggregate, low};
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::rules::analysis_policy::prepare_rule_analysis;
use no_mistakes_core::codebase::rules::nextjs_no_caching::configure_effort_plan;
use no_mistakes_core::config::v2::{Effort, Unanalyzable};

#[test]
fn low_saved_shapes_route_opaque_inputs_and_preserve_direct_checks() {
    let root = effort_fixture().parent().unwrap().join("shape-fixture");
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let facts = collect_check_facts(
        &root,
        files.clone(),
        CheckFactPlan {
            nextjs_caching_low: true,
            source: true,
            ..Default::default()
        },
    );
    let mut config = config();
    config.effort = Some(Effort::Low);
    config.unanalyzable = Some(Unanalyzable::Advise);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    prepare_rule_analysis(&root, &mut config, &files, &sources).unwrap();
    let diagnostics =
        diagnostics_with_facts_for_aggregate(&root, &config, &facts, None, false).unwrap();
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("cache directives")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("next.tags")));
    assert!(!diagnostics
        .findings
        .iter()
        .chain(&diagnostics.advisories)
        .any(|finding| finding.file.ends_with("shadow.ts") || finding.file.ends_with("local.ts")));
    assert!(diagnostics
        .advisories
        .iter()
        .any(|finding| finding.file.ends_with("route.ts")));
    assert!(diagnostics
        .advisories
        .iter()
        .any(|finding| finding.file.ends_with("next.config.cjs")));
    // Spreads can supply fetch options; destructured segment names stay opaque.
    for (file, count) in [("spread.ts", 2), ("app/nested/layout.ts", 3)] {
        assert_eq!(
            diagnostics
                .advisories
                .iter()
                .filter(|finding| finding.file.ends_with(file))
                .count(),
            count
        );
        assert!(!diagnostics
            .findings
            .iter()
            .any(|finding| finding.file.ends_with(file)));
    }
    assert!(diagnostics
        .advisories
        .iter()
        .any(|finding| finding.file.ends_with("app/route.ts") && finding.line == 4));
    for file in &files {
        let source = std::fs::read_to_string(file).unwrap();
        let direct = no_mistakes_core::ast::with_program(file, &source, |program, _| {
            low::extract_program(file, &source, program)
        })
        .unwrap();
        assert_eq!(
            facts
                .ts
                .get(file)
                .unwrap()
                .nextjs_caching_low
                .as_ref()
                .unwrap(),
            &direct
        );
    }
}

#[test]
fn effort_planning_rejects_invalid_policy_before_requesting_facts() {
    let mut config = config();
    config.rules[0].options = serde_yaml::from_str("{ effort: invalid }").unwrap();
    let mut plan = CheckFactPlan::default();
    let error = configure_effort_plan(&config, &mut plan).unwrap_err();
    assert!(error.to_string().contains("invalid options.effort"));
    assert!(!plan.nextjs_caching && !plan.nextjs_caching_low);
}
