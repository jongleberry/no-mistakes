use super::check_with_graph;
use super::writes::mutated_exports;

// Output cases moved to cli_postgres_snapshot_no_mutable_sql_registry.
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn member_writes_abstain_without_facts_or_when_the_writer_did_not_parse() {
    let writer = PathBuf::from("/repo/src/mutate.ts");
    let missing = PathBuf::from("/repo/src/missing.ts");
    let mut facts = {
        let mut __init = CheckFactMap::default();
        __init.graph_files_complete = true;
        __init.graph_files = vec![missing, writer.clone()];
        __init
    };
    facts.ts.insert(
        writer,
        {
            let mut __init = CheckFileFacts::default();
            __init.ts = Arc::new({
                let mut __init = TsFileFacts::default();
                __init.parse_error = Some("boom".into());
                __init
            });
            __init
        }
        .into(),
    );
    let graph = from_raw_maps(
        PathBuf::from("/repo"),
        Default::default(),
        Default::default(),
    );
    assert!(mutated_exports(&graph, &facts, &super::RegistryRoutes::new(&facts)).is_empty());
}

#[test]
fn check_with_graph_reports_mutated_registry_identifier() {
    let (root, config, graph, facts) = registry_fixture("fail-member-write");
    let findings = check_with_graph(&root, &config, Some(&graph), &facts).unwrap();
    assert_registry_finding(&findings, 5);
}

pub(super) fn registry_fixture(
    case: &str,
) -> (
    PathBuf,
    super::NoMistakesConfig,
    super::DepGraph,
    CheckFactMap,
) {
    use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
    use no_mistakes_core::codebase::dependencies::graph::DepGraph;
    use no_mistakes_core::codebase::rules::postgres_sql_cross_file::graph_plan;
    use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
    use no_mistakes_core::config::v2::load_v2_config;

    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-no-mutable-sql-registry/fixture")
            .join(case),
    );
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let options: crate::postgres_sql_cross_file::Options =
        config.rules[0].try_rule_options().unwrap();
    let compiled = crate::postgres_sql_cross_file::compile(super::RULE_ID, &options).unwrap();
    let plan = graph_plan(&config).unwrap();
    let files = vec![
        root.join("src/tables.ts"),
        root.join("src/mutate.ts"),
        root.join("src/query.ts"),
    ];
    let facts = collect_check_facts(
        &root,
        files.clone(),
        CheckFactPlan {
            graph: plan.ts_fact_plan(),
            embedded_sql: true,
            embedded_sql_options: vec![compiled.embedded],
            ..Default::default()
        },
    );
    let graph = DepGraph::build_with_plan_file_list_and_check_facts(
        &root,
        &TsConfig {
            dir: root.clone(),
            paths_dir: root.clone(),
            ..Default::default()
        },
        plan,
        files,
        &facts,
    )
    .unwrap();
    (root, config, graph, facts)
}

pub(super) fn assert_registry_finding(findings: &[super::RuleFinding], line: usize) {
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, super::RULE_ID);
    assert_eq!(findings[0].file, "src/query.ts");
    assert_eq!(findings[0].line, line);
    assert_eq!(findings[0].target.as_deref(), Some("src/tables.ts"));
    assert_eq!(findings[0].import.as_deref(), Some("tables"));
}
