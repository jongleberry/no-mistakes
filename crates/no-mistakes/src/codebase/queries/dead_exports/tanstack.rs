use super::super::diagnostics::{QueryDiagnostics, Reason};
use super::super::shared::Target;
use super::next;
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_symbols::Export;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod ast;

const ROUTER_PACKAGES: &[&str] = &[
    "@tanstack/react-router",
    "@tanstack/solid-router",
    "@tanstack/vue-router",
    "@tanstack/react-start",
    "@tanstack/solid-start",
];
const START_PACKAGES: &[&str] = &["@tanstack/react-start", "@tanstack/solid-start"];
const ROUTE_FACTORIES: &[&str] = &[
    "createFileRoute",
    "createLazyFileRoute",
    "createRootRoute",
    "createRootRouteWithContext",
    "createServerFileRoute",
];
const ENTRY_EXTENSIONS: &[&str] = &["ts", "tsx", "js", "jsx", "mts", "mjs"];

pub(super) struct TanstackContext {
    rel_str: String,
    has_router: bool,
    has_start: bool,
    routes_dir: Result<PathBuf, (PathBuf, Reason, String)>,
    route_export: bool,
}

impl TanstackContext {
    pub(super) fn analyze(target: &Target, source: &Arc<str>) -> Option<Self> {
        let manifest = target
            .abs_file
            .ancestors()
            .skip(1)
            .take_while(|p| p.starts_with(&target.root))
            .map(|dir| dir.join("package.json"))
            .find(|path| target.visible_files().contains(path))?;
        let pkg_root = manifest.parent()?.to_path_buf();
        let deps =
            dependency_entries_from_source_store(&manifest, ALL_DEPENDENCY_FIELDS, &target.sources);
        let has_start = deps
            .iter()
            .any(|dep| START_PACKAGES.contains(&dep.name.as_str()));
        let has_router = has_start
            || deps
                .iter()
                .any(|dep| ROUTER_PACKAGES.contains(&dep.name.as_str()));
        if !has_router {
            return None;
        }
        let route_export = target
            .session
            .with_program(&target.abs_file, source, |program, _| {
                ast::is_tanstack_route_export(program)
            })
            .unwrap_or(false);
        let routes_dir = if route_export {
            read_routes_dir(target, &pkg_root)
        } else {
            Ok(pkg_root.join("src").join("routes"))
        };
        let rel = target.abs_file.strip_prefix(&pkg_root).ok()?;
        let rel_str = no_mistakes_invocation::RepoPath::slash_portable_display(rel);
        Some(Self {
            rel_str,
            has_router,
            has_start,
            routes_dir,
            route_export,
        })
    }

    pub(super) fn evaluate(
        &self,
        target: &Target,
        export: &Export,
        diagnostics: &mut QueryDiagnostics,
    ) -> (Option<&'static str>, bool) {
        if export.is_type_only {
            return (None, false);
        }
        if self.has_start && is_start_entry(&self.rel_str, export) {
            return (Some("tanstack-start-entry"), false);
        }
        if self.has_router && export.name == "Route" && self.route_export {
            match &self.routes_dir {
                Ok(routes_dir) if is_in_routes_dir(&target.abs_file, routes_dir) => {
                    return (Some("tanstack-route"), false);
                }
                Err((file, reason, message)) => {
                    diagnostics.record_gap(file, &target.root, *reason, message.clone());
                    return (None, true);
                }
                Ok(_) => {}
            }
        }
        (None, false)
    }
}

fn read_routes_dir(target: &Target, pkg_root: &Path) -> Result<PathBuf, (PathBuf, Reason, String)> {
    let normalize = crate::codebase::ts_resolver::normalize_path;
    let config_path = pkg_root.join("tsr.config.json");
    if !target.visible_files().contains(&config_path) {
        return Ok(normalize(&pkg_root.join("src").join("routes")));
    }
    let fail = |reason, message| (config_path.clone(), reason, message);
    let text = target
        .sources
        .read_source_path(&config_path)
        .map_err(|err| fail(Reason::OperationalError, err.to_string()))?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        fail(
            Reason::ParseError,
            format!("invalid tsr.config.json: {err}"),
        )
    })?;
    let Some(obj) = value.as_object() else {
        return Err(fail(
            Reason::ParseError,
            "invalid tsr.config.json: expected a JSON object".to_string(),
        ));
    };
    let Some(raw) = obj.get("routesDirectory") else {
        return Ok(normalize(&pkg_root.join("src").join("routes")));
    };
    let Some(dir) = raw.as_str() else {
        return Err(fail(
            Reason::ParseError,
            "invalid tsr.config.json: routesDirectory must be a string".to_string(),
        ));
    };
    Ok(normalize(&pkg_root.join(dir)))
}

fn is_start_entry(rel: &str, export: &Export) -> bool {
    rel.rsplit_once('.')
        .filter(|(_, ext)| ENTRY_EXTENSIONS.contains(ext))
        .is_some_and(|(stem, _)| match stem {
            "src/router" => matches!(export.name.as_str(), "getRouter" | "createRouter"),
            "src/start" => export.name == "startInstance",
            "src/server" => next::is_default_value(export),
            _ => false,
        })
}

fn is_in_routes_dir(abs_file: &Path, routes_dir: &Path) -> bool {
    abs_file.strip_prefix(routes_dir).is_ok_and(|rest| {
        !no_mistakes_invocation::RepoPath::slash_portable_display(rest)
            .split('/')
            .any(|segment| segment.starts_with('-'))
    })
}
