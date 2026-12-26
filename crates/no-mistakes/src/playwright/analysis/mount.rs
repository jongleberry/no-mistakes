use super::context::RouteIndex;
use crate::codebase::config::NEXT_CONFIG_NAMES;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::{config::Settings, routes::Route};
use no_mistakes_playwright::playwright_config::{ast_nav, exclude_written, Property};
use oxc_ast::ast::{Expression, Program};
use std::path::Path;

pub(crate) fn is_config(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| NEXT_CONFIG_NAMES.contains(&name))
}

/// Project the mount from the same parsed program as the other TS facts.
pub(crate) fn from_program(program: &Program<'_>) -> Option<String> {
    let mut bindings = ast_nav::top_level_object_bindings(program);
    exclude_written(program, &mut bindings);
    let config = ast_nav::matcher_export(program, &bindings, |_| false)?;
    let Property::Value(entry, _) = ast_nav::lookup(config, &bindings, "basePath") else {
        return None;
    };
    let Expression::StringLiteral(path) = entry.value.get_inner_expression() else {
        return None;
    };
    let mount = path.value.as_str()?;
    (mount.starts_with('/') && !mount.ends_with('/')).then(|| mount.to_owned())
}

fn app_mount(root: &Path, settings: &Settings, facts: &dyn TsFactLookup) -> Option<String> {
    let app = no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let parent = app.parent().filter(|_| app.ends_with("app"))?;
    let package = parent
        .parent()
        .filter(|path| parent.ends_with("src") && path.starts_with(root))
        .unwrap_or(parent);
    let mut configs = NEXT_CONFIG_NAMES
        .iter()
        .filter_map(|name| facts.get_ts_facts(&package.join(name)));
    let config = configs.next()?;
    configs
        .next()
        .is_none()
        .then(|| config.next_mount.clone())
        .flatten()
}

pub(crate) fn route_index(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    routes: &[Route],
) -> RouteIndex {
    let mut index = super::routes_index::route_index(root, routes);
    index.next_mount = facts.and_then(|files| app_mount(root, settings, files));
    index
}
