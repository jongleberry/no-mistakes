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
    pkg_root: PathBuf,
    has_router: bool,
    has_start: bool,
    routes_dir: Result<String, (PathBuf, Reason, String)>,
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
            Ok("src/routes".to_string())
        };
        Some(Self {
            pkg_root,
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
        let Ok(rel) = target.abs_file.strip_prefix(&self.pkg_root) else {
            return (None, false);
        };
        let rel_str = no_mistakes_invocation::RepoPath::slash_portable_display(rel);
        if self.has_start && is_start_entry(&rel_str, export) {
            return (Some("tanstack-start-entry"), false);
        }
        if self.has_router && export.name == "Route" && self.route_export {
            match &self.routes_dir {
                Ok(routes_dir) if is_in_routes_dir(&rel_str, routes_dir) => {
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

fn read_routes_dir(target: &Target, pkg_root: &Path) -> Result<String, (PathBuf, Reason, String)> {
    let config_path = pkg_root.join("tsr.config.json");
    if !target.visible_files().contains(&config_path) {
        return Ok("src/routes".to_string());
    }
    let text = target
        .sources
        .read_source_path(&config_path)
        .map_err(|err| {
            (
                config_path.clone(),
                Reason::OperationalError,
                err.to_string(),
            )
        })?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        (
            config_path.clone(),
            Reason::ParseError,
            format!("invalid tsr.config.json: {err}"),
        )
    })?;
    let Some(raw) = value.get("routesDirectory") else {
        return Ok("src/routes".to_string());
    };
    let Some(dir) = raw.as_str() else {
        return Err((
            config_path,
            Reason::ParseError,
            "invalid tsr.config.json: routesDirectory must be a string".to_string(),
        ));
    };
    let trimmed = dir.trim_start_matches("./").trim_end_matches('/');
    Ok(if trimmed == "." {
        String::new()
    } else {
        trimmed.to_string()
    })
}

fn is_start_entry(rel: &str, export: &Export) -> bool {
    let Some((stem, ext)) = rel.rsplit_once('.') else {
        return false;
    };
    if !ENTRY_EXTENSIONS.contains(&ext) {
        return false;
    }
    match stem {
        "src/router" => matches!(export.name.as_str(), "getRouter" | "createRouter"),
        "src/start" => export.name == "startInstance",
        "src/server" => next::is_default_value(export),
        _ => false,
    }
}

fn is_in_routes_dir(rel: &str, routes_dir: &str) -> bool {
    let prefix = if routes_dir.is_empty() {
        rel
    } else if let Some(rest) = rel
        .strip_prefix(routes_dir)
        .and_then(|s| s.strip_prefix('/'))
    {
        rest
    } else {
        return false;
    };
    !prefix.split('/').any(|segment| segment.starts_with('-'))
}
