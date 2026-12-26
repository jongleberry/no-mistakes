use super::config::{exempt, sink};
use super::traces::{node_label, shortest};
use super::*;
use crate::config::v2::schema::EffectKindConfig;
fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/fixture")
}
#[test]
fn iteration_helpers_share_the_canonical_graph_and_report_shortest_paths() {
    let findings = crate::codebase::rules::run_check(&root(), None, None).unwrap();
    let findings = findings
        .into_iter()
        .filter(|finding| finding.rule == RULE_ID)
        .collect::<Vec<_>>();
    for line in [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 19, 21, 22] {
        assert!(
            findings
                .iter()
                .any(|finding| finding.file == "src/entry.mts" && finding.line == line),
            "missing line {line}: {findings:#?}"
        );
    }
    assert!(
        findings
            .iter()
            .any(|finding| finding.line == 5 && finding.message.contains("lookup → inner → read")),
        "{findings:#?}"
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.line == 11 && finding.message.contains("forEach callback")),
        "{findings:#?}"
    );
    assert!(
        findings.iter().any(
            |finding| finding.line == 21 && finding.message.contains("transaction client only")
        ),
        "{findings:#?}"
    );
    for line in [23, 26, 28, 29, 42, 44] {
        assert!(
            !findings
                .iter()
                .any(|finding| finding.line == line && finding.file.ends_with("entry.mts")),
            "{findings:#?}"
        );
    }
    assert_eq!(
        findings,
        crate::codebase::rules::run_check(&root(), None, None)
            .unwrap()
            .into_iter()
            .filter(|finding| finding.rule == RULE_ID)
            .collect::<Vec<_>>()
    );
}
#[test]
fn configured_baseline_and_effect_categories_preserve_occurrences() {
    let root = root();
    let run =
        |name| crate::codebase::rules::run_check(&root, Some(&root.join(name)), None).unwrap();
    let allowed = run("allow.yml");
    assert!(!allowed
        .iter()
        .any(|finding| finding.file == "src/entry.mts" && finding.line == 5));
    assert!(!allowed.iter().any(
        |finding| finding.file == "src/entry.mts" && finding.import.as_deref() == Some("read")
    ));
    assert!(
        allowed
            .iter()
            .any(|finding| finding.file == "src/entry.mts" && finding.line == 7),
        "{allowed:#?}"
    );
    assert_eq!(run("category.yml"), run(".no-mistakes.yml"));
    assert!(run("filtered.yml")
        .iter()
        .all(|finding| finding.file == "src/entry.mts"));
    assert!(run("disabled.yml").is_empty());
    let unknown = crate::codebase::rules::run_check(&root, Some(&root.join("unknown.yml")), None)
        .unwrap_err();
    assert!(unknown
        .to_string()
        .contains("unknown effects kind `absent`"));
    for name in [
        "missing.yml",
        "unknown.yml",
        "bad-file.yml",
        "bad-line.yml",
        "null-options.yml",
    ] {
        assert!(
            crate::codebase::rules::run_check(&root, Some(&root.join(name)), None).is_err(),
            "{name}"
        );
    }
}
#[test]
fn shortest_path_and_spelling_helpers_are_deterministic() {
    let effect = EffectKindConfig {
        functions: vec!["read".into()],
        transaction_functions: vec!["tx.query".into()],
        batch_functions: vec!["batch".into()],
        ..Default::default()
    };
    assert_eq!(sink(&effect, "client.read"), Some(false));
    assert_eq!(sink(&effect, "tx.query"), Some(true));
    assert_eq!(sink(&effect, "other.query"), None);
    assert!(exempt(&effect, "client.batch"));
    assert!(!exempt(&effect, "lookup"));
    assert!(shortest(std::iter::empty()).is_none());
    assert_eq!(
        shortest(
            [
                Reach {
                    path: vec!["z".into()],
                    cross_file_hops: 0,
                    transaction: true,
                },
                Reach {
                    path: vec!["a".into(), "b".into()],
                    cross_file_hops: 0,
                    transaction: false,
                }
            ]
            .into_iter()
        )
        .unwrap()
        .path,
        ["z"]
    );
    assert_eq!(
        shortest(
            [
                Reach {
                    path: vec!["Remote/read".into(), "write".into()],
                    cross_file_hops: 1,
                    transaction: false,
                },
                Reach {
                    path: vec!["Source/read".into(), "write".into()],
                    cross_file_hops: 0,
                    transaction: false,
                },
            ]
            .into_iter()
        )
        .unwrap()
        .path,
        ["Source/read", "write"]
    );
}

#[test]
fn transaction_only_and_alternate_batch_paths_have_distinct_diagnostics() {
    let findings = crate::codebase::rules::run_check(&root(), None, None).unwrap();
    let lookup = |name| {
        findings
            .iter()
            .find(|finding| {
                finding.import.as_deref() == Some(name) && finding.file == "src/entry.mts"
            })
            .unwrap()
    };
    assert!(lookup("transactional")
        .message
        .contains("transaction client only"));
    assert!(!lookup("mixed").message.contains("transaction client only"));
    assert!(lookup("batchAndRead")
        .message
        .contains("batchAndRead → read"));
    assert!(!findings
        .iter()
        .any(|finding| matches!(finding.import.as_deref(), Some("batchAlias" | "onlyBatch"))));
    assert!(!findings
        .iter()
        .any(|finding| finding.file == "src/disabled.mts"));
    assert_eq!(node_label(&NodeId::file("module.mts")), "module");
}
#[test]
fn per_item_metadata_is_explicit_demand_and_display_roots_remain_supported() {
    let file = root().join("src/entry.mts");
    let facts = crate::codebase::ts_source::facts::collect_ts_facts(
        std::slice::from_ref(&file),
        crate::codebase::ts_source::facts::TsFactPlan {
            function_calls: true,
            ..crate::codebase::ts_source::facts::TsFactPlan::imports()
        },
    );
    let facts = facts.get(&file).unwrap();
    assert!(!facts.function_calls().is_empty());
    assert!(facts.per_item_calls.is_empty());
    let site = ResolvedCallSite {
        file,
        caller: Some("display".into()),
        caller_id: None,
        line: 1,
        offset: 1,
        invocation: crate::codebase::dependencies::extract::InvocationKind::Call,
        source_callee: "callee".into(),
        target: crate::codebase::dependencies::graph::ResolvedCallTarget::Unknown,
        alternatives: Vec::new(),
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        target_node: None,
    };
    assert_eq!(source_node(&site), NodeId::symbol(&site.file, "display"));
}
#[test]
fn batch_wrappers_do_not_exempt_eager_queries_or_shadowed_aliases() {
    let findings = crate::codebase::rules::run_check(&root(), None, None).unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding.file == "src/entry.mts" && finding.line == 60));
    assert!(findings
        .iter()
        .any(|finding| finding.file == "src/entry.mts" && finding.line == 63));
    // The loop header is evaluated before the per-item body; only the helper
    // invocation in the body should be reported on this source line.
    assert!(!findings
        .iter()
        .any(|finding| finding.file == "src/entry.mts"
            && finding.line == 68
            && finding.import.as_deref() == Some("read")));
}
#[test]
fn repeated_calls_and_named_callbacks_on_one_line_remain_distinct() {
    let findings = crate::codebase::rules::run_check(&root(), None, None).unwrap();
    for line in [70, 71] {
        let occurrences = findings
            .iter()
            .filter(|finding| finding.file == "src/entry.mts" && finding.line == line)
            .collect::<Vec<_>>();
        assert_eq!(occurrences.len(), 2, "{occurrences:#?}");
        assert!(occurrences[0].message.ends_with("(occurrence 1)"));
        assert!(occurrences[1].message.ends_with("(occurrence 2)"));
    }
}
#[test]
fn statically_named_configured_member_callbacks_are_effect_occurrences() {
    let findings = crate::codebase::rules::run_check(&root(), None, None).unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding.file == "src/entry.mts"
            && finding.line == 72
            && finding.import.as_deref() == Some("client.read")));
}
#[test]
fn named_const_alias_callbacks_keep_their_actual_binding_use_offset() {
    let findings = crate::codebase::rules::run_check(&root(), None, None).unwrap();
    for line in [74, 75] {
        assert!(
            findings
                .iter()
                .any(|finding| finding.file == "src/entry.mts"
                    && finding.line == line
                    && finding.import.as_deref() == Some("lookupAlias")),
            "{findings:#?}"
        );
    }
}

#[test]
fn binding_targets_match_imports_callbacks_and_transitive_sinks_without_name_collisions() {
    let root = root().with_file_name("targets-fixture");
    let findings = crate::codebase::rules::run_check(&root, None, None).unwrap();
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>(),
        [11, 12, 13, 14, 16, 18, 19, 20, 21, 23, 24, 25, 26, 27, 28, 29]
            .map(|line| ("src/entry.mts", line))
    );
    assert!(findings
        .iter()
        .any(|finding| finding.line == 28 && finding.message.contains("lookup → inner → load")));
    assert!(findings.iter().any(
        |finding| finding.line == 29 && finding.message.contains("cachedLookup → valkey.hget")
    ));
    assert!(findings.iter().any(|finding| {
        finding.line == 24
            && finding.message.contains("forEach callback")
            && finding
                .target
                .as_deref()
                .is_some_and(|target| target.starts_with("valkey:"))
    }));
}

#[test]
fn binding_targets_require_nonempty_module_and_export_selectors() {
    let root = root().with_file_name("targets-fixture");
    for name in ["invalid-module.yml", "invalid-export.yml"] {
        let error =
            crate::codebase::rules::run_check(&root, Some(&root.join(name)), None).unwrap_err();
        assert!(error.to_string().contains("non-empty module and export"));
    }
}

#[test]
fn legacy_transaction_spellings_take_precedence_over_binding_targets() {
    let root = root().with_file_name("targets-fixture");
    let findings =
        crate::codebase::rules::run_check(&root, Some(&root.join("transaction.yml")), None)
            .unwrap();
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert!(findings
        .iter()
        .any(|finding| finding.line == 13 && finding.message.contains("transaction client only")));
    assert!(findings
        .iter()
        .any(|finding| finding.line == 18 && !finding.message.contains("transaction client only")));
}

#[test]
fn adding_binding_targets_retains_legacy_lists_without_duplicate_occurrences() {
    let root = root().with_file_name("targets-fixture");
    let findings =
        crate::codebase::rules::run_check(&root, Some(&root.join("mixed.yml")), None).unwrap();
    // Legacy spellings intentionally still select the shadowed parameter at 38.
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [11, 14, 16, 19, 20, 26, 28, 38]
    );
}

#[test]
fn callback_occurrences_keep_their_own_bindings_within_one_caller() {
    let root = root().with_file_name("callbacks-fixture");
    let findings = crate::codebase::rules::run_check(&root, None, None).unwrap();
    assert!(findings
        .iter()
        .all(|finding| finding.file == "src/entry.mts"));
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.line, finding.import.as_deref().unwrap()))
            .collect::<Vec<_>>(),
        [
            (6, "read"),
            (13, "cache.get"),
            (20, "lookup"),
            (27, "read"),
            (27, "read"),
            (29, "read"),
        ]
    );
    let repeated = findings
        .iter()
        .filter(|finding| finding.line == 27)
        .collect::<Vec<_>>();
    assert!(repeated[0].message.ends_with("(occurrence 1)"));
    assert!(repeated[1].message.ends_with("(occurrence 2)"));
    assert!(findings
        .iter()
        .find(|finding| finding.line == 29)
        .unwrap()
        .message
        .contains("map callback"));
}

#[path = "tests/projections.rs"]
mod projections;

#[path = "tests/typed_clients.rs"]
mod typed_clients;

mod alternatives;

#[path = "tests/alternative_traversal.rs"]
mod alternative_traversal;

#[path = "tests/provenance_clients.rs"]
mod provenance_clients;

mod namespace_shadows;

#[path = "tests/provenance_cases.rs"]
mod provenance_cases;

#[path = "tests/superseded_provenance.rs"]
mod superseded_provenance;
#[path = "tests/type_import_order.rs"]
mod type_import_order;

#[path = "tests/sink_paths.rs"]
pub(crate) mod sink_paths;

#[path = "tests/sink_trace_parity.rs"]
mod sink_trace_parity;

mod capped_cursor;

mod bounded_shapes;

mod call_reachability;

mod stage_import_workload;

mod candidate_selection;

#[test]
fn multi_caller_callback_helper_reports_only_effect_reaching_call_sites() {
    let callback_param_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/callback-param-fixture");
    let findings = crate::codebase::rules::run_check(&callback_param_root, None, None).unwrap();
    let rule_findings: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == RULE_ID)
        .collect();
    let lines: Vec<_> = rule_findings
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(
        lines,
        vec![
            ("src/entry.mts", 34),
            ("src/entry.mts", 38),
            ("src/entry.mts", 42),
            ("src/entry.mts", 46),
        ]
    );
    assert!(
        !findings
            .iter()
            .any(|finding| finding.rule == "unused-disable-directive"),
        "call-site disable directive on line 50 should suppress line 51 cleanly: {findings:#?}"
    );
    assert!(
        rule_findings
            .iter()
            .all(|finding| finding.message.contains("per-item callback argument")),
        "{rule_findings:#?}"
    );
}

#[test]
fn effect_pairs_scan_once_and_keep_distinct_sink_and_batch_policies() {
    use crate::codebase::dependencies::graph::GraphBuildPlan;
    let root = root();
    let ts = crate::codebase::dependencies::TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &ts,
        GraphBuildPlan {
            calls: true,
            ..Default::default()
        },
    )
    .unwrap();
    let mut config = NoMistakesConfig::default();
    let read = EffectKindConfig {
        categories: [("lookup".into(), vec!["read".into()])].into(),
        ..Default::default()
    };
    let batch = EffectKindConfig {
        batch_functions: vec!["read".into()],
        ..read.clone()
    };
    config.effects.insert("read".into(), read);
    config.effects.insert("batch".into(), batch);
    let kinds = ["read".into(), "batch".into(), "read".into()];
    let observer = crate::diagnostics::InvocationObserver::new(true);
    crate::diagnostics::with_observer(Some(observer.clone()), || {
        let mut projections = candidate_policy::sink_sites(&graph, &config, &kinds);
        let visits = graph.resolved_call_sites().len() as u64;
        let first = projections.next().unwrap();
        assert_eq!(first.kind, "read");
        assert!(!first.sinks.is_empty());
        let second = projections.next().unwrap();
        assert_eq!(second.kind, "batch");
        assert!(second.sinks.is_empty());
        assert_eq!(observer.snapshot().work[SINK_SITES_METRIC], visits);
        assert_eq!(
            projections.next().unwrap().sinks.keys().collect::<Vec<_>>(),
            first.sinks.keys().collect::<Vec<_>>()
        );
        assert!(projections.next().is_none());
        assert_eq!(observer.snapshot().work[SINK_SITES_METRIC], visits * 2);
    });
}
