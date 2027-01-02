use crate::codebase::dependencies::graph::{ResolvedCallSite, ResolvedCallTarget};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::NoMistakesConfig;
use no_mistakes_register_ops::queues::{transaction::RULE, transaction_typescript::check};

fn is_ambiguous(site: &ResolvedCallSite) -> bool {
    !site.alternatives().is_empty() || matches!(site.target, ResolvedCallTarget::Alternatives(_))
}

#[test]
fn repeated_receiver_replacement_produces_known_only_ambiguous_candidates() {
    let root = normalize_path(
        &crate::test_support::rule_fixture_root("queue-no-enqueue-in-transaction")
            .join("scoped-handles"),
    );
    let (graph, facts) = crate::test_support::queue_graph(root.clone());
    let sites = graph.call_sites_in_file(&root.join("src/ambiguous.ts"));
    for callee in ["queueClient.send", "safeClient.send"] {
        let site = sites
            .iter()
            .find(|site| site.source_callee.as_ref() == callee)
            .unwrap_or_else(|| panic!("missing call site {callee}"));
        assert!(is_ambiguous(site), "{callee}: {site:?}");
        assert!(!site.has_unknown_target(), "{callee}: {site:?}");
        assert_eq!(site.targets().len(), 2, "{callee}: {site:?}");
    }
    let config: NoMistakesConfig = serde_yaml::from_str(
        "version: 2\nrules:\n  - rule: queue-no-enqueue-in-transaction\n    scope: repository\n    include:\n      - src/ambiguous.ts\n      - src/reexported-handle.ts\n    options:\n      beginTransactions: [{ module: \"@sample/transactions\", export: beginTransaction }]\n      publishers: [{ module: \"@sample/jobs\", export: enqueue }]\n",
    )
    .unwrap();
    (RULE.validate)(&config.rules[0]).unwrap();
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
            (
                "src/ambiguous.ts",
                7,
                Some("<unknown>"),
                Some("unanalyzable")
            ),
            (
                "src/ambiguous.ts",
                21,
                Some("<unknown>"),
                Some("unanalyzable")
            ),
            (
                "src/ambiguous.ts",
                22,
                Some("<unknown>"),
                Some("unanalyzable")
            ),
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
