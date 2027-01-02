use super::super::{
    nextjs_no_caching, require_storybook_stories, rule_enabled, NEXTJS_NO_API_ROUTES,
    NEXTJS_NO_CACHING, REQUIRE_STORYBOOK_STORIES, SERVER_ROUTE_CLIENT_BOUNDARY,
    TEST_NO_UNMOCKED_DYNAMIC_IMPORTS,
};
use crate::codebase::check_facts::CheckFactPlan;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;

pub(super) fn standalone_fact_plan(config: &NoMistakesConfig) -> Result<CheckFactPlan> {
    let dynamic_imports = rule_enabled(config, TEST_NO_UNMOCKED_DYNAMIC_IMPORTS);
    let boundary = rule_enabled(config, SERVER_ROUTE_CLIENT_BOUNDARY);
    let nextjs_api_routes = rule_enabled(config, NEXTJS_NO_API_ROUTES);
    let nextjs_caching = rule_enabled(config, NEXTJS_NO_CACHING);
    let storybook = rule_enabled(config, REQUIRE_STORYBOOK_STORIES);
    let mut plan = CheckFactPlan {
        imports: dynamic_imports,
        retry_idempotency: rule_enabled(
            config,
            crate::codebase::rules::NO_FRESH_IDEMPOTENCY_KEY_IN_RETRY,
        ),
        symbols: storybook,
        react: storybook,
        dynamic_imports,
        nextjs_caching,
        storybook,
        server_route_client_boundary: boundary,
        raw_source: nextjs_api_routes,
        source: dynamic_imports || nextjs_caching || storybook,
        ..CheckFactPlan::default()
    };
    nextjs_no_caching::configure_effort_plan(config, &mut plan)?;
    require_storybook_stories::configure_effort_plan(config, &mut plan)?;
    Ok(plan)
}
