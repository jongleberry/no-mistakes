use super::context::{AppMount, RouteIndex};
use crate::codebase::config::NEXT_CONFIG_NAMES;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::playwright::fsutil::VisiblePathSnapshot;
use crate::playwright::{config::Settings, routes::Route};
pub(super) use no_mistakes_playwright::analysis::mount_warnings::candidates;
use no_mistakes_playwright::playwright_config::{ast_nav, writes::exclude_config_writes, Property};
use oxc_ast::ast::{Expression, Program};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn is_config(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| NEXT_CONFIG_NAMES.contains(&name))
}

pub(crate) fn prepared(
    path: &Path,
    enabled: bool,
    program: &Program<'_>,
    source: &str,
) -> AppMount {
    if enabled && is_config(path) {
        from_program(program, source)
    } else {
        AppMount::default()
    }
}

/// Project the mount from the same parsed program as the other TS facts.
fn from_program(program: &Program<'_>, source: &str) -> AppMount {
    let mut bindings = ast_nav::mount_bindings(program);
    let unreadable = |start| AppMount::Unresolved {
        file: String::new(),
        line: ast_nav::source_line(source, start),
    };
    let written = exclude_config_writes(program, &mut bindings);
    // A wrapper is not itself evidence of a mount. Follow its first
    // argument through local aliases and nested wrapper calls.
    let mut evidence = None;
    let Some((config, shadowed)) =
        ast_nav::mount_object(program, &bindings, &written, &mut evidence)
    else {
        // A wholesale imported config can supply every key, like an opaque
        // spread. Importing a wrapper alone does not supply the config.
        return evidence
            .map(unreadable)
            .or_else(|| {
                no_mistakes_playwright::playwright_config::imported_default_line(
                    program, &bindings, source,
                )
                .map(|line| AppMount::Unresolved {
                    file: String::new(),
                    line,
                })
            })
            .unwrap_or_default();
    };
    if shadowed {
        bindings.clear();
    }
    let entry = match ast_nav::lookup(config, &bindings, "basePath") {
        Property::Absent => return AppMount::Absent,
        Property::Value(entry, _) => entry,
        Property::Unknown(span) | Property::Accessor(span) => return unreadable(span.start),
    };
    let mut value = entry.value.get_inner_expression();
    let mut seen = std::collections::BTreeSet::new();
    while let Expression::Identifier(alias) = value {
        let name = alias.name.as_str();
        let Some(initializer) = bindings.get(name).filter(|_| seen.insert(name)) else {
            return unreadable(entry.span.start);
        };
        value = initializer.get_inner_expression();
    }
    let mount = no_mistakes_playwright::playwright_config::literals::optional_string(value, source);
    match mount {
        Some(path) if path.is_empty() => AppMount::Absent,
        Some(path) if path.starts_with('/') && !path.ends_with('/') => AppMount::Known(path),
        _ => unreadable(entry.span.start),
    }
}

pub(super) fn app_config(
    root: &Path,
    settings: &Settings,
    snapshot: &VisiblePathSnapshot,
) -> Option<(PathBuf, PathBuf)> {
    let app = no_mistakes_invocation::RepoPath::resolve_os_path(root, &settings.frontend_root);
    let parent = app.parent().filter(|_| app.ends_with("app"))?;
    let package = parent
        .parent()
        .filter(|path| parent.ends_with("src") && path.starts_with(root))
        .unwrap_or(parent);
    let classifier = snapshot.classifier_for(root);
    let mut configs = NEXT_CONFIG_NAMES
        .iter()
        .map(|name| package.join(name))
        .filter(|path| {
            classifier
                .classification_for(path)
                .is_some_and(crate::codebase::ts_source::FileClassification::target_is_file)
        });
    let config = configs.next()?;
    configs
        .next()
        .is_none()
        .then(|| (package.to_owned(), config))
}

fn app_mount(
    root: &Path,
    settings: &Settings,
    facts: &dyn TsFactLookup,
    snapshot: &VisiblePathSnapshot,
) -> Option<AppMount> {
    let (_, config) = app_config(root, settings, snapshot)?;
    let entry = facts.get_ts_facts(&config)?;
    if entry.parse_error.is_some() {
        return None;
    }
    let mut mount = entry.next_mount.clone();
    if let AppMount::Unresolved { file, .. } = &mut mount {
        *file = crate::codebase::ts_source::relative_slash_path(root, &config);
    }
    Some(mount)
}

pub(crate) fn route_index(
    root: &Path,
    settings: &Settings,
    facts: Option<&dyn TsFactLookup>,
    snapshot: &VisiblePathSnapshot,
    routes: &[Route],
) -> RouteIndex {
    let mut index = super::routes_index::route_index(root, routes);
    index.next_mount = facts
        .and_then(|files| app_mount(root, settings, files, snapshot))
        .unwrap_or_default();
    index
}
