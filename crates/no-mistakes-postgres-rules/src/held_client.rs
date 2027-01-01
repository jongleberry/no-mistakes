//! Cross-module PostgreSQL held-client analysis over plain-data call projections.

pub mod model;
pub mod options;

mod allow_entries;
mod analyze;
mod entry_map;
mod external;
mod factory_calls;
mod factory_holds;
pub(crate) mod factory_options;
mod factory_overlap;
mod factory_selection;
mod field_pools;
mod helpers;
mod holds;
mod local_sites;
mod local_sites_guards;
mod mappers;
mod pool_ctor;
mod pool_exports;
mod pool_factory;
mod pool_use;
mod pools;
mod summaries;
mod typed_pools;

#[cfg(test)]
#[path = "held_client/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "held_client/pool_ctor_tests.rs"]
mod pool_ctor_tests;

#[cfg(test)]
#[path = "held_client/helpers_tests.rs"]
mod helpers_tests;

#[cfg(test)]
#[path = "held_client/factory_calls_tests.rs"]
mod factory_calls_tests;

#[cfg(test)]
#[path = "held_client/entry_map_tests.rs"]
mod entry_map_tests;

#[cfg(test)]
#[path = "held_client/pool_use_tests.rs"]
mod pool_use_tests;

#[cfg(test)]
#[path = "held_client/pools_tests.rs"]
mod pools_tests;

#[cfg(test)]
#[path = "held_client/external_tests.rs"]
mod external_tests;

#[cfg(test)]
#[path = "held_client/pool_factory_tests.rs"]
mod pool_factory_tests;

#[cfg(test)]
#[path = "held_client/holds_tests.rs"]
mod holds_tests;

#[cfg(test)]
#[path = "held_client/factory_options_tests.rs"]
mod factory_options_tests;

#[cfg(test)]
#[path = "held_client/factory_holds_tests.rs"]
mod factory_holds_tests;

pub use factory_calls::EntryCalls;

use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::FxHashSet;

pub const RULE_ID: &str = "postgres-held-client-imported-calls";
pub const TARGET_HELD_POOL_QUERY: &str = "held-pool-query";
pub const TARGET_EXTERNAL_CALL: &str = "external-call";

pub fn check(
    project: &model::ProjectProjection,
    compiled: &options::CompiledOptions,
    selected_files: &FxHashSet<model::FileId>,
    custom_message: Option<&str>,
) -> Vec<RuleFinding> {
    check_audited(project, compiled, selected_files, custom_message, None)
}

pub fn check_audited(
    project: &model::ProjectProjection,
    compiled: &options::CompiledOptions,
    selected_files: &FxHashSet<model::FileId>,
    custom_message: Option<&str>,
    usage: Option<&AllowUsage>,
) -> Vec<RuleFinding> {
    if selected_files.is_empty() {
        return Vec::new();
    }
    let pool_resolver = pools::PoolResolver::build(project, compiled);
    let mut summary_index =
        summaries::SummaryIndex::build(project, compiled, &pool_resolver, usage.is_some());
    let mut findings = analyze::collect_findings(
        project,
        compiled,
        &pool_resolver,
        &mut summary_index,
        selected_files,
        (custom_message, usage),
    );
    findings.sort();
    findings
}

// A helper constructed by a call can include bound arguments. The projection
// marks an unknown prefix as a spread at zero, including across imports.
fn report_unknown_arguments(
    project: &model::ProjectProjection,
    helpers: &helpers::HelperResolver,
    id: model::FileId,
    findings: &mut Vec<RuleFinding>,
) {
    let file = project.file(id);
    for site in &file.call_sites {
        let Some(spread) = site.spread_at else {
            continue;
        };
        let obscured = |slot: usize| spread <= slot;
        let helper = helpers.resolve(project, id, site).is_some_and(|slots| {
            obscured(slots.callback_argument) || slots.pool_argument.is_some_and(obscured)
        });
        let factory = helpers
            .resolve_factory(project, id, site)
            .is_some_and(|entry| entry.pool_argument.map_or(spread == 0, obscured));
        if !helper && !factory {
            continue;
        }
        findings.push(local_sites::make_finding(&file.path, site, "unanalyzable",
            "The configured transaction entry has an unknown argument prefix. Export a function with explicit parameters and pass its arguments directly so the client lifetime can be checked.", None));
    }
}
