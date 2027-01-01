use super::{
    check_with_prepared_facts_and_session, tsconfig_catalog, Arc, CheckFactMap, NoMistakesConfig,
    Path, Result, RuleFinding,
};
use no_mistakes_core::codebase::ts_resolver::TsConfig;

pub fn check_with_facts(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
    shared: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::new(
        no_mistakes_core::diagnostics::current(),
    );
    session.insert_visible_paths(
        root,
        std::sync::Arc::new(
            no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_paths(
                root,
                shared.files(),
            ),
        ),
    );
    let sources = session.visible_paths(root).source_store_for(root);
    let (tsconfig, catalog) =
        tsconfig_catalog::for_request(root, config, tsconfig_path, shared, &sources)?;
    let catalog = Arc::new(catalog);
    let supplemented = no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::supplement_runner_facts(root, config, &catalog, shared, &session, &sources);
    let shared = supplemented.as_ref().unwrap_or(shared);
    check_with_prepared_facts_and_session(
        root, config, &tsconfig, &catalog, shared, &session, &sources,
    )
}

#[doc(hidden)]
pub fn check_with_prepared_facts(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig: &TsConfig,
    shared: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let catalog = Arc::new(tsconfig_catalog::forced(root, tsconfig));
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::new(
        no_mistakes_core::diagnostics::current(),
    );
    session.insert_visible_paths(
        root,
        std::sync::Arc::new(
            no_mistakes_core::codebase::ts_source::VisiblePathSnapshot::from_paths(
                root,
                shared.files(),
            ),
        ),
    );
    let sources = session.visible_paths(root).source_store_for(root);
    let supplemented = no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::supplement_runner_facts(root, config, &catalog, shared, &session, &sources);
    let shared = supplemented.as_ref().unwrap_or(shared);
    check_with_prepared_facts_and_session(
        root, config, tsconfig, &catalog, shared, &session, &sources,
    )
}
