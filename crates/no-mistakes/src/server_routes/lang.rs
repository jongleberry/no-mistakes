use crate::codebase::lang_frontends::{
    lang_config_from_v2, lang_config_is_empty, LangFileFacts, NativeHttpCallFact,
};
use crate::codebase::testing_analysis::test_filter::TestFileFilter;
use crate::config::v2::ConfigView;
use crate::server_routes::graph::{build_filter, PreparedServerAnalysis};
use crate::server_routes::model::{FileFacts, RouteSite};
use crate::server_routes::types::Framework;
use globset::GlobSet;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[path = "lang_native.rs"]
mod native;

pub(crate) fn merge_language_route_facts_with_calls(
    prepared: &PreparedServerAnalysis,
    facts: &mut HashMap<PathBuf, FileFacts>,
    mut native_calls: Option<&mut HashMap<PathBuf, Vec<NativeHttpCallFact>>>,
    cli_filter: Option<&GlobSet>,
) {
    let Some(config) = prepared.config.as_ref() else {
        return;
    };
    merge_configured_lang_routes(
        prepared,
        facts,
        native_calls.as_deref_mut(),
        cli_filter,
        config,
    );
    native::merge_dotnet_routes(
        prepared,
        facts,
        native_calls.as_deref_mut(),
        cli_filter,
        config,
    );
    native::merge_swift_routes(prepared, facts, native_calls, cli_filter, config);
}

fn merge_configured_lang_routes(
    prepared: &PreparedServerAnalysis,
    facts: &mut HashMap<PathBuf, FileFacts>,
    mut native_calls: Option<&mut HashMap<PathBuf, Vec<NativeHttpCallFact>>>,
    cli_filter: Option<&GlobSet>,
    config: &crate::config::v2::NoMistakesConfig,
) {
    let lang = lang_config_from_v2(config);
    if lang_config_is_empty(&lang) {
        return;
    }
    let dataset = prepared.session.dataset(&prepared.root);
    let all_files = dataset.paths_for(&prepared.root);
    let sources = dataset.sources_for(&prepared.root);
    let collected =
        prepared
            .session
            .lang_frontend_facts(&prepared.root, &all_files, &lang, &sources);
    let config_route_filter = build_filter(&ConfigView::new(config).server_route_globs())
        .ok()
        .flatten();
    let test_filter = prepared.session.test_file_filter(&prepared.root, config);
    let skipped = sources.skipped_sources();
    for map in crate::codebase::lang_frontends::each_lang_map(&collected) {
        for path in &map.unread_files {
            let Some(reason) = skipped.get(path) else {
                continue;
            };
            let rel = path.strip_prefix(&prepared.root).unwrap_or(path);
            if config_route_filter.as_ref().is_none_or(|f| f.is_match(rel))
                && cli_filter.is_none_or(|f| f.is_match(rel))
                && !test_filter.is_match(&prepared.root, path)
            {
                facts
                    .entry(path.clone())
                    .or_default()
                    .diagnostics
                    .push((1, reason.clone()));
            }
        }
        for file in map.files.values() {
            merge_file_routes(
                &prepared.root,
                file,
                facts,
                cli_filter,
                config_route_filter.as_ref(),
                Some(&test_filter),
            );
            merge_http_clients(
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
}

#[expect(
    clippy::too_many_arguments,
    reason = "Merges typed and legacy client calls in one pass"
)]
fn merge_http_clients(
    root: &Path,
    path: &Path,
    calls: &[String],
    call_facts: &[NativeHttpCallFact],
    facts: &mut HashMap<PathBuf, FileFacts>,
    native_calls: Option<&mut HashMap<PathBuf, Vec<NativeHttpCallFact>>>,
    cli_filter: Option<&GlobSet>,
    test_filter: Option<&TestFileFilter>,
) {
    let rel = path.strip_prefix(root).unwrap_or(path);
    if (calls.is_empty() && call_facts.is_empty())
        || cli_filter.is_some_and(|filter| !filter.is_match(rel))
        || test_filter.is_some_and(|filter| filter.is_match(root, path))
    {
        return;
    }
    if !call_facts.is_empty() {
        if let Some(typed) = native_calls {
            typed
                .entry(path.to_path_buf())
                .or_default()
                .extend(call_facts.iter().cloned());
            return;
        }
    }
    let entry = &mut facts.entry(path.to_path_buf()).or_default().client_calls;
    if !call_facts.is_empty() {
        entry.extend(call_facts.iter().map(|c| c.path.clone()));
    } else {
        entry.extend(calls.iter().cloned());
    }
}

fn merge_file_routes(
    root: &Path,
    file: &LangFileFacts,
    facts: &mut HashMap<PathBuf, FileFacts>,
    cli_filter: Option<&GlobSet>,
    config_route_filter: Option<&GlobSet>,
    test_filter: Option<&TestFileFilter>,
) {
    if file.route_handlers.is_empty() && file.routes.is_empty() {
        return;
    }
    let rel = file.path.strip_prefix(root).unwrap_or(&file.path);
    let matches_config = config_route_filter
        .map(|filter| filter.is_match(rel))
        .unwrap_or(true);
    let matches_cli = cli_filter
        .map(|filter| filter.is_match(rel))
        .unwrap_or(true);
    let is_test = test_filter.is_some_and(|filter| filter.is_match(root, &file.path));
    if !(matches_config && matches_cli && !is_test) {
        return;
    }
    let entry = &mut facts.entry(file.path.clone()).or_default().routes;
    if !file.routes.is_empty() {
        entry.extend(file.routes.iter().map(|r| RouteSite {
            file: file.path.clone(),
            line: r.line,
            binding: r.handler.clone(),
            method: r.method.clone(),
            raw_path: r.path.clone(),
            path: r.path.clone(),
            query_params: Vec::new(),
            framework: Framework::Heuristic,
            implicit_head: r.implicit_head,
        }));
    } else {
        entry.extend(
            file.route_handlers
                .iter()
                .map(|(raw_path, _handler)| RouteSite {
                    file: file.path.clone(),
                    line: 0,
                    binding: String::new(),
                    method: "*".to_string(),
                    raw_path: raw_path.clone(),
                    path: raw_path.clone(),
                    query_params: Vec::new(),
                    framework: Framework::Heuristic,
                    implicit_head: false,
                }),
        );
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "lang_tests.rs"]
mod tests;
