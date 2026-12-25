//! Shared call-graph root selection, argument scope, and call-site helpers.

pub(crate) mod argument_scope;
pub(crate) mod root;
mod root_files;
pub(crate) mod roots;
mod shared;

pub(crate) use argument_scope::{argument_facts_covered, requires_arguments};
pub use argument_scope::{configure_argument_facts, ArgumentFactScope};
pub(crate) use shared::{expand_roots, root_options, SharedRoots};

use crate::codebase::dependencies::graph::{NodeId, ResolvedCallSite};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::module_facts::arguments::ArgumentValues;
use crate::config::v2::NoMistakesConfig;

pub(crate) const FORBIDDEN_CALLS_RULE_ID: &str = "forbidden-calls";
pub(crate) use no_mistakes_rules_testing::test_no_live_repository_scan::RULE_ID as TEST_NO_LIVE_REPOSITORY_SCAN_RULE_ID;

pub(crate) fn site_source_node(site: &ResolvedCallSite) -> NodeId {
    site.caller.as_deref().map_or_else(
        || NodeId::file(&site.file),
        |symbol| {
            site.caller_id.map_or_else(
                || NodeId::symbol(&site.file, symbol),
                |id| NodeId::callable(&site.file, symbol.to_string(), id),
            )
        },
    )
}

pub(crate) fn call_argument_values(facts: &TsFileFacts, offset: u32) -> Option<&ArgumentValues> {
    // Recovered syntax and failed semantic ownership cannot prove a predicate.
    if facts.operational_error.is_some() || facts.parse_error.is_some() || facts.fatal_parse_error {
        return None;
    }
    let module = facts.module_bindings.as_deref()?;
    // The fact owner withholds argument proofs for binding-unsafe diagnostics;
    // an unrelated opaque module load does not invalidate these recorded facts.
    if !module
        .diagnostics
        .iter()
        .all(crate::codebase::ts_source::module_facts::argument_safe_diagnostic)
    {
        return None;
    }
    module.call_arguments.as_deref()?.get(&offset)
}

/// True when a call-policy application names a `vitest:` collection root.
pub fn vitest_roots_configured(config: &NoMistakesConfig) -> bool {
    catalog_root_configured(config, "vitest")
        || (crate::codebase::testing_analysis::hooks().vitest_roots_configured)(config)
}

/// True when a forbidden-calls application names a `playwright:` collection root.
pub fn playwright_roots_configured(config: &NoMistakesConfig) -> bool {
    catalog_root_configured(config, "playwright")
}

/// Report the Vitest configs that a call root of this rule needs and that were not read.
pub(crate) fn report_unresolved_vitest(
    config: &NoMistakesConfig,
    rule: &str,
    catalog: Option<&super::PreparedVitestProjectCatalog>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) {
    let Some(catalog) = catalog else {
        return;
    };
    // A project declared in `tests.vitest.projects` does not depend on a config.
    let declared =
        |name: &serde_yaml::Value| name.as_str().is_some_and(|name| catalog.declares(name));
    let every_project = rule == TEST_NO_LIVE_REPOSITORY_SCAN_RULE_ID
        && super::test_no_live_repository_scan::uses_default_roots(config);
    let needs_configs = every_project
        || catalog_roots(config, rule, "vitest").iter().any(|root| {
            root.as_sequence()
                .is_none_or(|names| !names.iter().all(declared))
        });
    if needs_configs {
        super::vitest_project_catalog::record_unresolved_vitest_projects(
            session,
            rule,
            catalog.unresolved(),
        );
    }
}

fn catalog_root_configured(config: &NoMistakesConfig, key: &str) -> bool {
    !catalog_roots(config, FORBIDDEN_CALLS_RULE_ID, key).is_empty()
}

/// The value of every catalog root of this kind, such as `true` or a name list.
fn catalog_roots(config: &NoMistakesConfig, rule: &str, key: &str) -> Vec<serde_yaml::Value> {
    config
        .rule_applications(rule)
        .iter()
        .filter_map(|application| application.options.get("roots")?.as_sequence())
        .flatten()
        .filter_map(|root| root.get(key).cloned())
        .collect()
}

/// Prepare runner catalogs for declared call roots and integration-suite ownership.
#[doc(hidden)]
pub fn prepare_root_catalogs(
    root: &std::path::Path,
    config: &NoMistakesConfig,
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
) -> (
    Option<super::PreparedVitestProjectCatalog>,
    Option<super::PreparedPlaywrightProjectCatalog>,
) {
    (
        vitest_roots_configured(config).then(|| {
            super::prepare_vitest_project_catalog(root, config, snapshot, tsconfig_catalog)
        }),
        (playwright_roots_configured(config)
            || config
                .tests
                .playwright
                .projects
                .values()
                .any(|policy| !policy.integration_suites.is_empty() && policy.include.is_empty()))
        .then(|| {
            super::prepare_playwright_project_catalog(root, config, snapshot, tsconfig_catalog)
        }),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
