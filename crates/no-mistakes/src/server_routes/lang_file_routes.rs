use super::{FileFacts, Framework, LangFileFacts, RouteSite, TestFileFilter};
use crate::codebase::lang_frontends::append_unmatched_handler_note;
use globset::GlobSet;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(in crate::server_routes) fn merge(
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
    let allowed = |path: &Path| {
        let rel = path.strip_prefix(root).unwrap_or(path);
        config_route_filter.is_none_or(|filter| filter.is_match(rel))
            && cli_filter.is_none_or(|filter| filter.is_match(rel))
            && test_filter.is_none_or(|filter| !filter.is_match(root, path))
    };
    let file_allowed = allowed(&file.path);
    let diagnostics: Vec<_> =
        file.route_diagnostics
            .iter()
            .filter(|(line, _)| {
                file_allowed
                    || file.mount_handlers.get(line).is_some_and(|handlers| {
                        handlers.iter().any(|(handler, _)| allowed(handler))
                    })
            })
            .map(|(line, message)| {
                let mut message = message.clone();
                append_unmatched_handler_note(
                    &mut message,
                    file.mount_handlers
                        .get(line)
                        .into_iter()
                        .flatten()
                        .filter(|(handler, _)| allowed(handler))
                        .map(|(_, route)| route),
                );
                (*line, message)
            })
            .collect();
    let has_routes = !file.routes.is_empty() || !file.route_handlers.is_empty();
    if diagnostics.is_empty() && (!file_allowed || !has_routes) {
        return;
    }
    let merged = facts.entry(file.path.clone()).or_default();
    merged.diagnostics.extend(diagnostics);
    if !file_allowed {
        return;
    }
    let entry = &mut merged.routes;
    if !file.routes.is_empty() {
        entry.extend(file.routes.iter().map(|r| RouteSite {
            file: file.path.clone(),
            line: r.line,
            binding: r.handler.clone(),
            method: r.method.clone(),
            raw_path: r.path.clone(),
            path: r.matching_path(&file.route_handlers).into_owned(),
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
