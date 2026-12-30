use super::application::Analysis;
use super::identifier_finding;
use super::local_sources::export_is_unbounded;
use super::scan;

// Output cases moved to cli_postgres_snapshot_no_unbounded_sql_identifier.
use crate::postgres_sql_cross_file::{Provenance, SqlCall};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::dependencies::extract::{
    ExportedBinding, ImportedBinding, ImportedBindingKind,
};
use no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps;
use no_mistakes_core::codebase::postgres::EmbeddedSqlCall;
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn imported_config_without_prepared_producer_facts_is_not_unbounded() {
    assert!(!export_is_unbounded(
        &CheckFactMap::default(),
        Path::new("/repo/src/config.ts"),
        "config"
    ));
}

#[test]
fn same_file_or_literal_exports_are_not_unbounded_identifier_sources() {
    let file = PathBuf::from("/repo/src/query.ts");
    let mut facts = CheckFactMap::default();
    facts.ts.insert(
        file.clone(),
        {
            let mut __init = CheckFileFacts::default();
            __init.ts = Arc::new({
                let mut __init = TsFileFacts::default();
                __init.imported_bindings = vec![ImportedBinding {
                    specifier: "./query".into(),
                    local: "schema".into(),
                    imported: "schema".into(),
                    kind: ImportedBindingKind::Named,
                    is_type_only: false,
                }];
                __init.exported_bindings = vec![ExportedBinding {
                    specifier: None,
                    local: "schema".into(),
                    exported: "schema".into(),
                }];
                __init
            });
            __init
        }
        .into(),
    );
    let mut forward = HashMap::new();
    forward.insert(file.clone(), vec![file.clone()]);
    let graph = from_raw_maps(PathBuf::from("/repo"), forward, Default::default());
    let owned = EmbeddedSqlCall::default();
    let call = SqlCall {
        file: file.clone(),
        span: (0, 1),
        call: &owned,
    };
    assert!(identifier_finding(
        Path::new("/repo"),
        &graph,
        &facts,
        &super::RegistryRoutes::new(&facts),
        &call,
        &Provenance::Reference {
            name: "schema".into(),
            scope: 0,
            offset: 0,
            members: vec![]
        },
    )
    .is_none());
}

#[test]
fn shadowed_process_and_unbounded_namespace_members_are_classified() {
    let file = PathBuf::from("/repo/src/query.ts");
    let mut facts = CheckFactMap::default();
    facts.ts.insert(
        file.clone(),
        {
            let mut __init = CheckFileFacts::default();
            __init.ts = Arc::new({
                let mut __init = TsFileFacts::default();
                __init.imported_bindings = vec![ImportedBinding {
                    specifier: "./process".into(),
                    local: "process".into(),
                    imported: "process".into(),
                    kind: ImportedBindingKind::Named,
                    is_type_only: false,
                }];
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
    let owned = EmbeddedSqlCall::default();
    let call = SqlCall {
        file: file.clone(),
        span: (0, 1),
        call: &owned,
    };
    assert!(identifier_finding(
        Path::new("/repo"),
        &graph,
        &facts,
        &super::RegistryRoutes::new(&facts),
        &call,
        &Provenance::ProcessEnv("SCHEMA".into()),
    )
    .is_none());
    assert!(identifier_finding(
        Path::new("/repo"),
        &graph,
        &facts,
        &super::RegistryRoutes::new(&facts),
        &call,
        &Provenance::Namespace {
            local: "t".into(),
            exported: "config".into(),
            members: vec!["config".into()],
        },
    )
    .is_none());
}

#[test]
fn scan_reports_unbounded_env_identifier() {
    use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
    use no_mistakes_core::codebase::dependencies::graph::DepGraph;
    use no_mistakes_core::codebase::rules::postgres_sql_cross_file::graph_plan;
    use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
    use no_mistakes_core::config::v2::load_v2_config;

    let root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/fail-bracket-env",
    ));
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let rule = &config.rules[0];
    let options: crate::postgres_sql_cross_file::Options = rule.try_rule_options().unwrap();
    let opts = crate::postgres_sql_cross_file::compile(super::RULE_ID, &options).unwrap();
    let plan = graph_plan(&config).unwrap();
    let files = vec![root.join("src/query.ts")];
    let facts = collect_check_facts(
        &root,
        files.clone(),
        CheckFactPlan {
            graph: plan.ts_fact_plan(),
            embedded_sql: true,
            embedded_sql_options: vec![opts.embedded.clone()],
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
    let filter = crate::path_filter::RulePathFilter::new(&root, &config, rule).unwrap();
    let calls = crate::postgres_sql_cross_file::sql_calls(&root, &opts, &facts);
    let returns = Default::default();
    let context = facts.for_sql_application_with_advice(0, rule.name.as_deref());
    let analysis = Analysis {
        filter: &filter,
        policy: no_mistakes_core::config::v2::Unanalyzable::Report,
        context: &context,
    };
    let findings = scan(&root, &opts, &graph, &facts, &calls, &returns, analysis);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, super::RULE_ID);
    assert_eq!(findings[0].file, "src/query.ts");
    assert_eq!(findings[0].line, 4);
    assert_eq!(findings[0].target.as_deref(), Some("process.env.SCHEMA"));
    assert_eq!(findings[0].import.as_deref(), Some("process.env.SCHEMA"));
}
