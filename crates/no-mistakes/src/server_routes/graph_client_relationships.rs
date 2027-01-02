include!("graph_client_pages.rs");

pub struct PreparedClientRelationships {
    graph_files: std::sync::Arc<crate::codebase::dependencies::graph::GraphFiles>,
    resolver: ImportResolver<'static>,
}

pub(super) struct ClientRelationshipInputs<'a> {
    pub(super) analysis: &'a PreparedServerAnalysis,
    pub(super) source_paths: &'a [ClientSource],
}

impl PreparedClientRelationships {
    pub fn new(
        source_files: &[PathBuf],
        tsconfig: &TsConfig,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let graph_files = std::sync::Arc::new(
            crate::codebase::dependencies::graph::GraphFiles::from_files(source_files.to_vec()),
        );
        let resolver = ImportResolver::new_owned_in_session(
            std::sync::Arc::new(tsconfig.clone()),
            std::sync::Arc::clone(&graph_files)
                as std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup>,
            session,
        );
        Self {
            graph_files,
            resolver,
        }
    }
}

pub(super) struct ClientSource {
    path: PathBuf,
    playwright_only: bool,
}

fn client_source_paths(
    prepared: &PreparedServerAnalysis,
    filter: Option<&GlobSet>,
    test_filter: Option<&crate::codebase::testing_analysis::test_filter::TestFileFilter>,
) -> Vec<ClientSource> {
    prepared
        .source_files
        .iter()
        .filter_map(|path| {
            let rel = path.strip_prefix(&prepared.root).unwrap_or(path);
            if filter.is_some_and(|filter| !filter.is_match(rel)) {
                return None;
            }
            // Tests cannot supply production routes or ordinary client edges, but
            // their Playwright requests still need origin and fixture resolution.
            let playwright_only = test_filter.is_some_and(|f| f.is_match(&prepared.root, path));
            if playwright_only && prepared.facts.get(path).is_none_or(|f| {
                f.playwright_routes.requests.is_empty() && f.playwright_routes.direct_refs.is_empty()
            }) {
                return None;
            }
            Some(ClientSource { path: path.clone(), playwright_only })
        })
        .collect()
}
