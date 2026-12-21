use crate::codebase::lang_frontends::{LangFileFacts, NativeHttpCallFact};
use crate::config::v2::ConfigView;
use crate::server_routes::graph::{build_filter, PreparedServerAnalysis};
use crate::server_routes::model::FileFacts;
use globset::GlobSet;
use std::collections::HashMap;
use std::path::PathBuf;

pub(super) fn merge_dotnet_routes(
    prepared: &PreparedServerAnalysis,
    facts: &mut HashMap<PathBuf, FileFacts>,
    native_calls: Option<&mut HashMap<PathBuf, Vec<NativeHttpCallFact>>>,
    cli_filter: Option<&GlobSet>,
    config: &crate::config::v2::NoMistakesConfig,
) {
    let projects =
        crate::codebase::dotnet::configured_projects(&prepared.root, &config.tests.dotnet);
    if projects.is_empty() {
        return;
    }
    let dataset = prepared.session.dataset(&prepared.root);
    let all_files = dataset.paths_for(&prepared.root);
    let sources = dataset.sources_for(&prepared.root);
    let collected = crate::codebase::dotnet::collect_dotnet_facts_with_sources(
        &prepared.root,
        &all_files,
        &projects,
        Some(&sources),
    );
    let config_route_filter = build_filter(&ConfigView::new(config).server_route_globs())
        .ok()
        .flatten();
    let test_filter = prepared.session.test_file_filter(&prepared.root, config);
    let mut native_calls = native_calls;
    for file in collected.files.values() {
        let lang_file = LangFileFacts {
            path: file.path.clone(),
            route_handlers: file.route_handlers.clone(),
            routes: file.routes.clone(),
            ..Default::default()
        };
        super::merge_file_routes(
            &prepared.root,
            &lang_file,
            facts,
            cli_filter,
            config_route_filter.as_ref(),
            Some(&test_filter),
        );
        super::merge_http_clients(
            &prepared.root,
            &file.path,
            &file.http_calls,
            &file.http_call_facts,
            facts,
            native_calls.as_deref_mut(),
            cli_filter,
            Some(&test_filter),
        );
    }
}

pub(super) fn merge_swift_routes(
    prepared: &PreparedServerAnalysis,
    facts: &mut HashMap<PathBuf, FileFacts>,
    native_calls: Option<&mut HashMap<PathBuf, Vec<NativeHttpCallFact>>>,
    cli_filter: Option<&GlobSet>,
    config: &crate::config::v2::NoMistakesConfig,
) {
    if config.tests.swift.packages.is_empty() {
        return;
    }
    let config_route_filter = build_filter(&ConfigView::new(config).server_route_globs())
        .ok()
        .flatten();
    let dataset = prepared.session.dataset(&prepared.root);
    let all_files = dataset.paths_for(&prepared.root);
    let sources = dataset.sources_for(&prepared.root);
    let collected = crate::codebase::swift::collect_swift_facts_with_toolchain(
        &prepared.root,
        &all_files,
        &config.tests.swift.packages,
        config.tests.swift.toolchain_version.as_deref(),
        Some(&sources),
    );
    let test_filter = prepared.session.test_file_filter(&prepared.root, config);
    let mut native_calls = native_calls;
    for file in collected.files.values() {
        // Swift server routes are strictly opt-in via configured projects.*.routes globs.
        if let Some(route_filter) = config_route_filter.as_ref() {
            let lang_file = LangFileFacts {
                path: file.path.clone(),
                routes: file.routes.clone(),
                ..Default::default()
            };
            super::merge_file_routes(
                &prepared.root,
                &lang_file,
                facts,
                cli_filter,
                Some(route_filter),
                Some(&test_filter),
            );
        }
        super::merge_http_clients(
            &prepared.root,
            &file.path,
            &[],
            &file.http_call_facts,
            facts,
            native_calls.as_deref_mut(),
            cli_filter,
            Some(&test_filter),
        );
    }
}
