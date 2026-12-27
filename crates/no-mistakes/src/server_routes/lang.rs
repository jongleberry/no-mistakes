use crate::codebase::lang_frontends::django_routes as django;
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
    for (path, calls) in &collected.python.python_clients {
        merge_http_clients(&prepared.root, path, calls, &[], facts, None, cli_filter, None);
    }
    let skipped = sources.skipped_sources();
    for map in crate::codebase::lang_frontends::each_lang_map(&collected) {
        let gap = |path| skipped.get_key_value(path);
        for (path, reason) in map.unread_files.iter().filter_map(gap) {
            let rel = path.strip_prefix(&prepared.root).unwrap_or(path);
            if config_route_filter.as_ref().is_none_or(|f| f.is_match(rel))
                && cli_filter.is_none_or(|f| f.is_match(rel))
                && !test_filter.is_match(&prepared.root, path)
            {
                let entry = facts.entry(path.clone()).or_default();
                entry.diagnostics.push((1, reason.clone()));
            }
        }
        for file in map.files.values() {
            let projected = django::project(file, &map.files, |path| {
                !test_filter.is_match(&prepared.root, path)
            });
            merge_file_routes(
                &prepared.root,
                projected.as_ref().unwrap_or(file),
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
    if file.route_handlers.is_empty() && file.routes.is_empty() && file.route_diagnostics.is_empty()
    {
        return;
    }
    let rel = file.path.strip_prefix(root).unwrap_or(&file.path);
    if config_route_filter.is_some_and(|filter| !filter.is_match(rel))
        || cli_filter.is_some_and(|filter| !filter.is_match(rel))
        || test_filter.is_some_and(|filter| filter.is_match(root, &file.path))
    {
        return;
    }
    let merged = facts.entry(file.path.clone()).or_default();
    merged
        .diagnostics
        .extend(file.route_diagnostics.iter().cloned());
    let entry = &mut merged.routes;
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
