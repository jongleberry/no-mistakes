use super::{FileFacts, HashMap, ImportResolution, Path, PathBuf, ResolvedMount, RouteSite};
use crate::server_routes::hono_imports::{resolve_export, ImportIndex};
use crate::server_routes::{
    source::relative_string,
    types::{Diagnostic, Severity},
    Framework,
};
use no_mistakes_ts_analysis::server_routes_extract::model::{ExpressMount, HonoExport, MountSite};

fn imported_path<'a>(
    path: &'a Path,
    local: &str,
    facts: &'a HashMap<PathBuf, FileFacts>,
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
) -> Option<String> {
    let import = imports.get(path, &facts[path], local)?;
    let (_, file, name) = resolve_export(path, import, None, facts, imports, resolver)?;
    match file.hono_exports.get(name)? {
        HonoExport::Path(value) => Some(value.clone()),
        _ => None,
    }
}

pub(in crate::server_routes) fn routes<'a>(
    root: &Path,
    path: &'a Path,
    file: &'a FileFacts,
    facts: &'a HashMap<PathBuf, FileFacts>,
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<RouteSite> {
    let mut routes = Vec::new();
    for (local, site) in &file.express_paths {
        if let Some(value) = imported_path(path, local, facts, imports, resolver) {
            let mut site = site.clone();
            site.path.clone_from(&value);
            site.raw_path = value;
            routes.push(site);
        } else {
            diagnostics.push(Diagnostic {
                affected_files: Default::default(),
                severity: Severity::Warning,
                file: relative_string(root, path),
                line: site.line,
                message: "Cannot resolve Express route path".into(),
            });
        }
    }
    routes
}

enum Child<'a> {
    Middleware,
    Value,
    Uncertain(&'a Path, &'a [String]),
    Router(&'a Path, &'a str),
}

fn child<'a>(
    path: &'a Path,
    local: &'a str,
    factory: bool,
    facts: &'a HashMap<PathBuf, FileFacts>,
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
) -> Option<Child<'a>> {
    let file = &facts[path];
    let (target, file, binding) = if let Some(import) = imports.get(path, file, local) {
        let Some((target, module, name)) =
            resolve_export(path, import, None, facts, imports, resolver)
        else {
            // Package middleware has no project router evidence.
            return (!import.source.starts_with('.')
                && resolver.resolve(&import.source, path).is_none())
            .then_some(Child::Middleware);
        };
        if !factory && matches!(module.hono_exports.get(name), Some(HonoExport::Handler)) {
            return Some(Child::Middleware);
        }
        let local = match name {
            "default" => module.exports.get(name).or(module.commonjs_export.as_ref()),
            _ => module.exports.get(name),
        };
        let Some(local) = local else {
            return module
                .hono_exports
                .contains_key(name)
                .then_some(Child::Value);
        };
        (target.as_path(), module, local.as_str())
    } else {
        (path, file, local)
    };
    if factory {
        let Some(factory) = file.express_factories.get(binding) else {
            return Some(Child::Middleware);
        };
        return Some(match &factory.returned {
            Some(router) => Child::Router(target, router),
            None => Child::Uncertain(target, &factory.routers),
        });
    }
    if file
        .bindings
        .get(binding)
        .is_some_and(|b| b.framework == Framework::Express)
    {
        Some(Child::Router(target, binding))
    } else {
        Some(Child::Value)
    }
}

pub(super) fn resolve_mount<'a>(
    (path, mount, site): (&'a PathBuf, &'a MountSite, &'a ExpressMount),
    facts: &'a HashMap<PathBuf, FileFacts>,
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
    mounts: &mut Vec<ResolvedMount>,
) -> Option<&'static str> {
    let mut record = |target: &Path, binding: &str, prefix| {
        mounts.push(ResolvedMount {
            parent_file: path.clone(),
            parent: mount.parent.clone(),
            child_file: target.to_path_buf(),
            child: binding.to_owned(),
            prefix,
            requires_parent: false,
        });
    };
    match child(path, &mount.child, site.factory, facts, imports, resolver) {
        Some(Child::Middleware | Child::Value) => return None,
        Some(Child::Uncertain(target, routers)) => {
            // A missing prefix blocks the fallback only for a called factory.
            for router in routers {
                record(target, router, None);
            }
        }
        Some(Child::Router(target, binding)) => {
            if let Some(source) = &site.required_prefix {
                if !super::child::pathless_require(source, path, facts, resolver) {
                    record(target, binding, None);
                    return Some("Cannot resolve CommonJS mount prefix");
                }
            }
            let prefix = mount.prefix.clone().or_else(|| {
                let first = site.imported_prefix.as_ref()?;
                imported_path(path, first, facts, imports, resolver).or_else(|| {
                    // An unresolved import used in a route path position is
                    // evidence of a prefix. Other values can be middleware.
                    (!facts[path].express_path_names.contains(first)
                        && !facts[path]
                            .express_paths
                            .iter()
                            .any(|(name, _)| name == first))
                    .then(|| "/".to_owned())
                })
            });
            let warning = prefix
                .is_none()
                .then_some("Cannot resolve Express mount prefix");
            record(target, binding, prefix);
            return warning;
        }
        None if facts[path].evidence_only => return None,
        None => {}
    }
    Some("Cannot resolve Express child router")
}
