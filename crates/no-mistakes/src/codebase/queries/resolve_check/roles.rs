use super::classification::is_declaration_file;
use super::classification::Importer;
use super::Status;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::queries::shared::rel_str;
use crate::codebase::ts_resolver::{
    compiler_local_target, is_stripped_query_or_fragment, EmitOptions, ImportClassification,
    VisiblePathLookup,
};
use std::path::Path;

pub(super) struct TargetRoles {
    pub(super) compiler: Option<Option<String>>,
    pub(super) runtime: Option<String>,
}

impl TargetRoles {
    pub(super) fn none() -> Self {
        Self {
            compiler: None,
            runtime: None,
        }
    }
}

pub(super) struct RoleRequest<'a> {
    pub(super) specifier: &'a str,
    pub(super) compiler_reference: bool,
    pub(super) require_load: bool,
    pub(super) status: Status,
    pub(super) erased: bool,
    pub(super) importer: Importer<'a>,
    pub(super) classification: &'a ImportClassification,
    pub(super) target_path: Option<&'a Path>,
    pub(super) visible: &'a dyn VisiblePathLookup,
}

fn is_json_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

fn is_compiler_module_file(path: &Path, emit: &EmitOptions) -> bool {
    is_indexable(path) || (is_json_file(path) && emit.resolves_json())
}

fn is_runtime_module_file(path: &Path) -> bool {
    is_indexable(path) || is_json_file(path)
}

pub(super) fn resolve_target_roles(req: RoleRequest<'_>) -> TargetRoles {
    // Keep the written path in `resolved`, but identify the same physical
    // files as graph traversal for both roles.
    let rel = |path: &Path| {
        let physical = req
            .importer
            .sources
            .query_links
            .get()
            // Direct file links are already distinct inventory nodes.
            .filter(|links| !links.links.contains_key(path))
            .and_then(|links| links.project(path));
        rel_str(physical.as_deref().unwrap_or(path), req.importer.root)
    };
    let resolved_runtime = || {
        (req.status == Status::Resolved && !req.erased)
            .then_some(req.target_path)
            .flatten()
            .filter(|path| !is_declaration_file(path))
            .map(rel)
    };
    if !req.compiler_reference {
        return TargetRoles {
            compiler: None,
            runtime: resolved_runtime(),
        };
    }
    match req.status {
        Status::External | Status::Unknown => return TargetRoles::none(),
        Status::UnknownAlias => {
            return TargetRoles {
                compiler: req.target_path.map(|path| Some(rel(path))),
                runtime: None,
            };
        }
        Status::Resolved | Status::Unresolved | Status::Ignored => {}
    }
    let mut roles = if req.classification.typescript_workspace_checked() {
        workspace_roles(&req, rel)
    } else {
        local_or_unconfigured_roles(&req, rel)
    };
    // Native modules and other non-source files are still loaded by require.
    if req.require_load && roles.runtime.is_none() {
        roles.runtime = resolved_runtime();
    }
    roles
}

fn workspace_roles(req: &RoleRequest<'_>, rel: impl Fn(&Path) -> String) -> TargetRoles {
    let compiler_path = req.classification.resolver_path();
    let runtime_path = (!req.erased)
        .then(|| req.classification.workspace_path())
        .flatten()
        .filter(|path| !is_declaration_file(path) && is_runtime_module_file(path));
    let compiler_from = |path: Option<&Path>| match path {
        Some(p)
            if is_stripped_query_or_fragment(req.specifier, p)
                || !is_compiler_module_file(p, req.importer.role_emit) =>
        {
            Some(None)
        }
        Some(p) => Some(Some(rel(p))),
        None => Some(None),
    };
    if matches!(req.status, Status::Resolved | Status::Unresolved)
        || compiler_path.is_some()
        || runtime_path.is_some()
    {
        return TargetRoles {
            compiler: compiler_from(compiler_path),
            runtime: runtime_path.map(&rel),
        };
    }
    TargetRoles::none()
}

fn local_or_unconfigured_roles(
    req: &RoleRequest<'_>,
    rel: impl Fn(&Path) -> String,
) -> TargetRoles {
    if let Some(local) = req.classification.resolver_path() {
        if is_stripped_query_or_fragment(req.specifier, local) {
            return TargetRoles {
                compiler: Some(None),
                runtime: None,
            };
        }
        if !is_indexable(local) {
            if is_json_file(local) {
                let compiler = if req.importer.role_emit.resolves_json() {
                    Some(Some(rel(local)))
                } else {
                    Some(None)
                };
                let runtime = (!req.erased && req.status == Status::Resolved).then(|| rel(local));
                return TargetRoles { compiler, runtime };
            }
            return TargetRoles {
                compiler: Some(None),
                runtime: None,
            };
        }
        let compiler_file = compiler_local_target(local, req.visible);
        let runtime = if req.erased || req.status != Status::Resolved {
            None
        } else if !is_declaration_file(local) {
            Some(rel(local))
        } else {
            req.classification
                .workspace_path()
                .filter(|path| !is_declaration_file(path) && is_runtime_module_file(path))
                .map(&rel)
        };
        return TargetRoles {
            compiler: Some(Some(rel(&compiler_file))),
            runtime,
        };
    }
    if let Some(ws) = req.classification.workspace_path() {
        let runtime = (!req.erased
            && req.status == Status::Resolved
            && !is_declaration_file(ws)
            && is_runtime_module_file(ws))
        .then(|| rel(ws));
        return TargetRoles {
            compiler: None,
            runtime,
        };
    }
    TargetRoles {
        compiler: (req.status == Status::Unresolved
            && req.importer.emit.resolution_mode().is_some())
        .then_some(None),
        runtime: None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "roles_tests.rs"]
mod roles_tests;
