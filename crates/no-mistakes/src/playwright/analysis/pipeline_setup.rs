use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::analysis::app_collect::collect_app_selector_occurrences_from_visible;
use crate::playwright::analysis::types::UniqueSelectorPolicy;
use crate::playwright::config::Settings;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::routes;
use crate::playwright::selectors::{self, AppSelector};
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;

pub(crate) use no_mistakes_playwright::analysis::pipeline_finish::PlaywrightSetup;

pub(crate) struct AppSelectorSetup {
    pub(crate) may_have_selector_sources: bool,
    pub(crate) app_selectors: Vec<AppSelector>,
    pub(crate) app_selector_occurrences: Arc<Vec<AppSelector>>,
}

mod discovery;
pub(crate) use discovery::discover_graph_tests;
#[doc(hidden)]
pub use discovery::discover_playwright_test_files;

pub(crate) fn collect_playwright_routes(
    root: &Path,
    settings: &Settings,
    require_routes: bool,
    route_demand: bool,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
) -> Result<Arc<Vec<routes::Route>>> {
    let route_root =
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let routes = if require_routes || route_demand {
        crate::perf_trace::trace("playwright.routes", || {
            crate::playwright::analysis::pipeline_routes::shared_playwright_routes(
                root, settings, facts, snapshot,
            )
        })
    } else {
        Arc::new(Vec::new())
    };
    if require_routes && routes.is_empty() {
        let route_display = route_root.strip_prefix(root).unwrap_or(&route_root);
        anyhow::bail!(
            "no Next.js page routes found under {}",
            route_display.display()
        );
    }
    Ok(routes)
}

pub(crate) fn collect_app_selectors(
    root: &Path,
    settings: &Settings,
    unique_selector_policy: &UniqueSelectorPolicy,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
    prepared_regexes: Option<&selectors::SelectorRegexes>,
) -> Result<AppSelectorSetup> {
    let may_have_selector_sources =
        validate_prepared_selector_source_errors(root, settings, facts, snapshot)?;
    let unique_html_id_scan = unique_selector_policy.html_ids && !settings.html_ids;
    let need_html_ids = settings.html_ids || unique_html_id_scan;
    let compiled_regexes;
    let app_selector_regexes = if let Some(regexes) =
        prepared_regexes.filter(|regexes| regexes.includes_html_ids() == need_html_ids)
    {
        regexes
    } else {
        compiled_regexes = selectors::compile_selector_regexes_with_html_ids(
            &settings.selector_attributes,
            &settings.component_selector_attributes,
            need_html_ids,
        );
        &compiled_regexes
    };
    let scan_html_ids = settings.html_ids || unique_html_id_scan;
    let app_selector_occurrences: Arc<Vec<AppSelector>> = if settings.selector_attributes.is_empty()
        && settings.component_selector_attributes.is_empty()
        && !settings.html_ids
        && !unique_html_id_scan
    {
        Arc::new(Vec::new())
    } else {
        crate::perf_trace::trace("playwright.app_selector_occurrences", || match facts {
            Some(facts) => {
                facts.get_or_compute_app_selector_occurrences(settings, scan_html_ids, &|| {
                    collect_app_selector_occurrences_from_visible(
                        root,
                        settings,
                        app_selector_regexes,
                        snapshot,
                    )
                })
            }
            None => collect_app_selector_occurrences_from_visible(
                root,
                settings,
                app_selector_regexes,
                snapshot,
            )
            .map(Arc::new),
        })?
    };
    let configured_attributes = settings
        .selector_attributes
        .iter()
        .chain(settings.component_selector_attributes.values())
        .map(String::as_str)
        .collect::<std::collections::HashSet<_>>();
    // Occurrences may include IDs requested only for uniqueness; coverage candidates may not.
    let mut app_selectors: Vec<_> = app_selector_occurrences
        .iter()
        .filter(|selector| {
            if selector.attribute == selectors::HTML_ID_ATTRIBUTE {
                return settings.html_ids
                    || configured_attributes.contains(selectors::HTML_ID_ATTRIBUTE);
            }
            configured_attributes.contains(selector.attribute.as_str())
        })
        .cloned()
        .collect();
    app_selectors.sort();
    app_selectors.dedup_by(|next, kept| {
        let same = next == kept;
        if same {
            kept.certainty = kept.certainty.min(next.certainty);
        }
        same
    });
    Ok(AppSelectorSetup {
        may_have_selector_sources,
        app_selectors,
        app_selector_occurrences,
    })
}

pub(crate) fn validate_prepared_selector_source_errors(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
) -> Result<bool> {
    let Some(facts) = facts else {
        // Standalone analysis has no prepared source inventory to validate.
        return Ok(true);
    };
    let include = crate::playwright::fsutil::build_config_globset(&settings.selector_include)?;
    let exclude = crate::playwright::fsutil::build_config_globset(&settings.selector_exclude)?;
    let source_files =
        crate::playwright::analysis::app_collect::collect_selector_source_files_from_visible(
            root,
            settings,
            &include,
            &exclude,
            settings.selector_include.is_empty(),
            snapshot,
        );
    for path in &source_files {
        if let Some(error) = facts.get_playwright_parse_error(path) {
            anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(
                path.display(),
                error
            ));
        }
    }
    Ok(!source_files.is_empty())
}
