/// Adds facts for files missing from a caller-provided sparse lookup while
/// preserving per-file Playwright facts. App-wide memoization is safe only
/// when the primary lookup and this graph describe the same file universe.
pub(crate) struct FallbackTsFactLookup<'a> {
    primary: &'a dyn TsFactLookup,
    fallback: &'a TsFactMap,
    prefer_fallback: bool,
    graph_files: &'a [PathBuf],
    reuse_primary_playwright_cache: bool,
}

impl<'a> FallbackTsFactLookup<'a> {
    pub(crate) fn new(
        primary: &'a dyn TsFactLookup,
        fallback: &'a TsFactMap,
        prefer_fallback: bool,
        graph_files: &'a [PathBuf],
        graph_visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    ) -> Self {
        let reuse_primary_playwright_cache = primary
            .graph_files()
            .is_some_and(|primary_files| same_graph_universe(primary_files, graph_visible));
        Self {
            primary,
            fallback,
            prefer_fallback,
            graph_files,
            reuse_primary_playwright_cache,
        }
    }

    fn playwright_scan_lookup(&self) -> &dyn TsFactLookup {
        if self.reuse_primary_playwright_cache {
            self.primary
        } else {
            self.fallback
        }
    }
}

pub(crate) fn playwright_fetch_parse_error(
    fallback: &TsFactMap,
    path: &Path,
) -> Option<Result<crate::fetch::file_facts::ParsedFileFacts, Unread>> {
    let facts = fallback.get(path)?;
    failure(
        facts.parse_error.as_deref(),
        facts.operational_error.as_deref(),
    )
    .map(Err)
}
