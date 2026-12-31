use std::path::PathBuf;
use std::sync::Arc;

pub(crate) fn prepared_with_empty_client_relationships(
    root: PathBuf,
    tsconfig: crate::codebase::ts_resolver::TsConfig,
    config: crate::config::v2::NoMistakesConfig,
    session: Arc<crate::codebase::analysis_session::AnalysisSession>,
) -> crate::server_routes::PreparedServerAnalysis {
    let client_relationships =
        super::super::graph::PreparedClientRelationships::new(&[], &tsconfig, &session);
    crate::server_routes::PreparedServerAnalysis {
        root,
        source_files: Arc::new(Vec::new()),
        tsconfig,
        config: Some(config),
        facts: crate::codebase::ts_source::facts::TsFactMap::default(),
        client_relationships,
        session,
    }
}

pub(crate) fn merge_language_route_facts(
    prepared: &crate::server_routes::PreparedServerAnalysis,
    facts: &mut std::collections::HashMap<PathBuf, crate::server_routes::model::FileFacts>,
) {
    super::super::lang::merge_language_route_facts_with_calls(prepared, facts, None, None);
}

#[test]
fn heuristic_get_and_delete_skip_options_and_literal_only_args() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/ast-snippets/server-routes/fixture/heuristic-config-get.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = crate::ast::with_program(&path, &source, |program, _| {
        crate::server_routes::extract::extract_program(&path, &source, program)
    })
    .unwrap();
    let routes: Vec<_> = facts
        .routes
        .iter()
        .map(|route| (route.method.as_str(), route.raw_path.as_str()))
        .collect();
    assert_eq!(
        routes,
        vec![
            ("get", "/real"),
            ("get", "/with-opts"),
            ("get", "/a"),
            ("get", "/b"),
            ("delete", "/c"),
            ("get", "/d"),
            ("get", "/f"),
            ("get", "/g"),
            ("get", "/h"),
            ("get", "/e"),
        ]
    );
}
