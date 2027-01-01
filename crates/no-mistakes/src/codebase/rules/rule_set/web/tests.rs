use super::CORE_FALLBACK;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver;
use crate::codebase::rules::require_storybook_stories::PreparedStorybookCheck;
use crate::codebase::rules::rule_set;
use crate::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::Path;
use std::sync::Arc;

#[test]
fn core_fallback_web_hooks_are_safe_without_registered_facade() {
    let web = rule_set::web();
    assert!(std::ptr::eq(web, &CORE_FALLBACK));

    let root = Path::new(".");
    let config = NoMistakesConfig::default();
    let rule = RuleDef::default();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let facts = CheckFactMap::default();
    let session = AnalysisSession::disabled();
    let catalog = TsConfigCatalog::from_visible_and_sources(root, &[], &[], &sources);
    let resolver = PreparedConfigResolver::new(&catalog, &[], &session);
    let graph =
        DepGraph::build_with_plan(root, &TsConfig::default(), GraphBuildPlan::default()).unwrap();

    (web.storybook_validate_options)(&rule, &config).unwrap();
    (web.vite_validate_options)(&rule).unwrap();
    (web.nextjs_interrupt_validate_options)(&rule).unwrap();
    (web.nextjs_redirect_validate_options)(&rule).unwrap();

    let alloc = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&alloc, "", oxc_span::SourceType::tsx()).parse();
    let opaque = (web.nested_controls_collect_program)("", &parsed.program, None);
    assert!(opaque.downcast_ref::<()>().is_some());
    assert!((web.nested_controls_diagnostics_with_graph)(
        root,
        &config,
        &[],
        (Some(&facts), Some(&graph)),
        &sources,
        Some(&session),
        false,
    )
    .unwrap()
    .findings
    .is_empty());
    let shared_opaque = (web.shared_pending_id_collect_program)("", &parsed.program, None);
    assert!(shared_opaque.downcast_ref::<()>().is_some());
    assert!((web.shared_pending_id_diagnostics_with_graph)(
        root,
        &config,
        &[],
        (Some(&facts), Some(&graph)),
        &sources,
        Some(&session),
        false,
    )
    .unwrap()
    .findings
    .is_empty());

    assert!(
        (web.storybook_configured_story_files)(root, &[], &config, &sources)
            .unwrap()
            .is_empty()
    );
    (web.storybook_authorize_configured_sources)(root, &config, &[], &sources);
    assert!((web.storybook_check_prepared)(PreparedStorybookCheck {
        root,
        config: &config,
        prepared_tsconfig_catalog: &catalog,
        shared: &facts,
        inferred_roots: None,
        session: &session,
        defer_suppression: false,
        sources: &sources,
    })
    .unwrap()
    .findings
    .is_empty());
    assert!((web.storybook_check_standalone)(root, &config, None)
        .unwrap()
        .is_empty());
    assert!(
        (web.vite_check_prepared)(root, &config, &[], &sources, false)
            .unwrap()
            .is_empty()
    );
    assert!((web.nextjs_interrupt_check)(
        root,
        &config,
        &facts,
        &graph,
        Some(&sources),
        None,
        Some(&session),
    )
    .unwrap()
    .findings
    .is_empty());
    assert!((web.nextjs_api_routes_check_files)(root, &config, &[])
        .unwrap()
        .is_empty());
    assert!(
        (web.nextjs_api_routes_check_aggregate)(root, &config, &facts, None, false)
            .unwrap()
            .is_empty()
    );
    assert!((web.nextjs_caching_check_files)(root, &config, &[])
        .unwrap()
        .is_empty());
    assert!(
        (web.nextjs_caching_diagnostics_aggregate)(root, &config, &facts, None, false)
            .unwrap()
            .findings
            .is_empty()
    );
    assert!(
        (web.nextjs_redirect_advisories_prepared)(root, &config, &[], &sources, &resolver)
            .unwrap()
            .is_empty()
    );
    assert!((web.nextjs_redirect_diagnostics_prepared)(
        root,
        &config,
        &[],
        &sources,
        None,
        &resolver,
        false,
    )
    .unwrap()
    .findings
    .is_empty());
    assert!((web.nextjs_redirect_finish_findings)(AnalysisDiagnostics::default()).is_empty());
}
