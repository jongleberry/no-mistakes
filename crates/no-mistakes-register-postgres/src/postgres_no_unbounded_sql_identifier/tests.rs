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
fn empty_scan_emits_no_findings() {
    let root = Path::new("/repo");
    let config = no_mistakes_core::config::v2::NoMistakesConfig::default();
    let rule = no_mistakes_core::config::v2::schema::RuleDef {
        rule: super::RULE_ID.into(),
        ..Default::default()
    };
    let opts = crate::postgres_sql_cross_file::compile(
        super::RULE_ID,
        &crate::postgres_sql_cross_file::Options::default(),
    )
    .unwrap();
    let filter = crate::path_filter::RulePathFilter::new(root, &config, &rule).unwrap();
    let facts = CheckFactMap::default();
    let graph = from_raw_maps(root.to_path_buf(), Default::default(), Default::default());
    let returns = Default::default();
    let context = facts.for_sql_application_with_advice(0, None);
    let analysis = Analysis {
        filter: &filter,
        policy: no_mistakes_core::config::v2::Unanalyzable::Report,
        context: &context,
    };
    assert!(scan(root, &opts, &graph, &facts, &[], &returns, analysis).is_empty());
}
