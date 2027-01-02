#[derive(Clone)]
pub struct TsFactMap {
    pub integration_route_links: crate::codebase::playwright_facts::integration::PreparedLinks,
    facts: crate::codebase::ts_source::FileIdMap<TsFactSlot>,
    plan: TsFactPlan,
    /// Unique generations keep independently mutated clones from sharing stale cache entries.
    playwright_scan_epoch: Arc<AtomicU64>,
    pub(crate) playwright_scan_generation: u64,
    pub(crate) app_selector_occurrences_cache: AppSelectorOccurrencesCache,
    pub(crate) playwright_routes_cache: PlaywrightRoutesCache,
    pub(crate) app_text_targets_cache: AppTextTargetsCache,
    pub(crate) route_reachable_files_cache: RouteReachableFilesCache,
}
