use super::{ExportDepRules, CORE_FALLBACK};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::test_support::from_typed_maps;
use crate::codebase::rules::forbidden_calls::RULE_ID as FORBIDDEN_CALLS;
use crate::codebase::rules::forbidden_dependencies::PreparedConfig;
use crate::codebase::rules::source_store_for_files;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::Path;

#[test]
fn core_fallback_export_dep_hooks_are_safe_noops() {
    let table: &ExportDepRules = &CORE_FALLBACK;
    let root = Path::new(".");
    let rule = RuleDef::default();
    let config = NoMistakesConfig::default();
    let graph = from_typed_maps(root.to_path_buf(), Default::default(), Default::default());
    let facts = CheckFactMap::default();
    let sources = source_store_for_files(&[]);
    let session = AnalysisSession::disabled();
    let workspace = session.workspace(root);

    (table.production_exports_validate)(&rule, root).unwrap();
    assert!(!(table.production_exports_uses_csharp_projects)(
        root,
        &config,
        &[]
    ));
    let out = (table.production_exports_check)(root, &config, &graph, &facts, None).unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());

    (table.forbidden_workspace_closure_validate)(&rule).unwrap();
    assert!(
        (table.forbidden_workspace_closure_check)(root, &config, &[], &sources)
            .unwrap()
            .is_empty()
    );

    (table.forbidden_calls_validate)(&rule).unwrap();
    assert!((table.forbidden_calls_graph_plan)(&config).is_none());
    let mut calls_config = NoMistakesConfig::default();
    calls_config.rules.push(RuleDef {
        rule: FORBIDDEN_CALLS.to_owned(),
        scope: Some(crate::config::v2::schema::RuleScope::Repository),
        enabled: true,
        ..RuleDef::default()
    });
    assert!(
        (table.forbidden_calls_graph_plan)(&calls_config)
            .unwrap()
            .calls
    );
    let out = (table.forbidden_calls_check)(root, &config, &graph, None, None, &[], None).unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());

    (table.forbidden_dependencies_validate)(&rule, root).unwrap();
    assert!(
        (table.forbidden_dependencies_check_with_config)(root, &config, None, None)
            .unwrap()
            .is_empty()
    );
    let prepared = PreparedConfig {
        path: None,
        sources: None,
        session: None,
    };
    let out = (table.forbidden_dependencies_diagnostics)(
        root, &config, prepared, &facts, None, None, &graph,
    )
    .unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());

    (table.cross_module_validate_component_spreads)(&rule).unwrap();
    let out = (table.cross_module_check)(&graph, &config, &facts, "rule").unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());

    (table.relative_imports_accept_options)(&rule).unwrap();
    (table.relative_imports_validate_options)(root, None, &config, &workspace).unwrap();
    let out = (table.relative_imports_check)(root, &config, &facts, &graph, &workspace, &session)
        .unwrap();
    assert!(out.findings.is_empty() && out.advisories.is_empty());
}
