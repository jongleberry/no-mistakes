pub fn configure_fact_context(
    context: &mut crate::codebase::ts_source::facts::TsFactContext,
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
) {
    configure_route_filter(context, config, || TestFileFilter::new(root, config));
}

fn configure_route_filter(
    context: &mut crate::codebase::ts_source::facts::TsFactContext,
    config: &crate::config::v2::NoMistakesConfig,
    test_filter: impl FnOnce() -> TestFileFilter,
) {
    context.http_client_helpers = std::sync::Arc::new(
        crate::fetch::configured_http_client_helpers(&config.tests.playwright.http_client_helpers),
    );
    if let Some(glob) = build_filter(&ConfigView::new(config).server_route_globs())
        .ok()
        .flatten()
    {
        context.set_server_route_filter(glob, Some(test_filter()));
    }
}
