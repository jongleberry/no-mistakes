use super::{check, validate_options};
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_and_playwright, CheckFactPlan,
};
use crate::codebase::dependencies::graph::{
    DepGraph, GraphBuildPlan, GraphFiles, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::dependencies::TsConfig;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::NoMistakesConfig;

fn is_ambiguous(site: &ResolvedCallSite) -> bool {
    !site.alternatives.is_empty() || matches!(site.target, ResolvedCallTarget::Alternatives(_))
}

#[test]
fn repeated_receiver_replacement_produces_known_only_ambiguous_candidates() {
    let root = normalize_path(
        &crate::test_support::rule_fixture_root("queue-no-enqueue-in-transaction")
            .join("scoped-handles"),
    );
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let plan = GraphBuildPlan {
        calls: true,
        imports: true,
        builtin_receivers: true,
        scoped_transaction_handles: true,
        ..Default::default()
    };
    let graph_files = GraphFiles::discover(&root);
    let files = graph_files.all().to_vec();
    let facts = collect_check_facts_with_graph_files_and_playwright(
        &root,
        files.clone(),
        files,
        CheckFactPlan {
            graph: plan.ts_fact_plan(),
            ..Default::default()
        },
        None,
    );
    let graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &tsconfig,
        plan,
        &graph_files,
        None,
        Some(&facts),
    )
    .unwrap();
    let sites = graph.call_sites_in_file(&root.join("src/ambiguous.ts"));
    for callee in ["queueClient.send", "safeClient.send"] {
        let site = sites
            .iter()
            .find(|site| site.source_callee == callee)
            .unwrap_or_else(|| panic!("missing call site {callee}"));
        assert!(is_ambiguous(site), "{callee}: {site:?}");
        assert!(!site.has_unknown_target(), "{callee}: {site:?}");
        assert_eq!(site.targets().len(), 2, "{callee}: {site:?}");
    }
    let config: NoMistakesConfig = serde_yaml::from_str(
        "version: 2\nrules:\n  - rule: queue-no-enqueue-in-transaction\n    scope: repository\n    include:\n      - src/ambiguous.ts\n      - src/reexported-handle.ts\n    options:\n      beginTransactions: [{ module: \"@sample/transactions\", export: beginTransaction }]\n      publishers: [{ module: \"@sample/jobs\", export: enqueue }]\n",
    )
    .unwrap();
    validate_options(&config.rules[0]).unwrap();
    let diagnostics = check(&root, &config, &graph, &facts, &|_, _| {
        no_mistakes_rules_queues::queue_no_enqueue_in_transaction::host::ConfiguredModule::Unknown
    })
    .unwrap();
    let mut actual: Vec<_> = diagnostics
        .findings
        .iter()
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.import.as_deref(),
                finding.target.as_deref(),
            )
        })
        .collect();
    actual.sort();
    assert_eq!(
        actual,
        vec![
            ("src/ambiguous.ts", 7, Some("<unknown>"), Some("unanalyzable")),
            ("src/ambiguous.ts", 21, Some("<unknown>"), Some("unanalyzable")),
            ("src/ambiguous.ts", 22, Some("<unknown>"), Some("unanalyzable")),
            (
                "src/ambiguous.ts",
                29,
                Some("queueClient.send"),
                Some("unanalyzable"),
            ),
            ("src/ambiguous.ts", 30, None, Some("unanalyzable")),
            (
                "src/reexported-handle.ts",
                5,
                Some("publish"),
                Some("@sample/jobs#enqueue"),
            ),
        ],
        "{:#?}",
        diagnostics.findings
    );
    assert!(diagnostics.advisories.is_empty());
}
