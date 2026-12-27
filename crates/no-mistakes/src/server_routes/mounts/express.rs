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
        let (target, module, name) = resolve_export(path, import, None, facts, imports, resolver)?;
        if !factory && matches!(module.hono_exports.get(name), Some(HonoExport::Handler)) {
            return Some(Child::Middleware);
        }
        let local = match name {
            "default" => module.exports.get(name).or(module.commonjs_export.as_ref()),
            _ => module.exports.get(name),
        }?;
        (target.as_path(), module, local.as_str())
    } else {
        (path, file, local)
    };
    if factory {
        return Some(Child::Router(target, file.express_factories.get(binding)?));
    }
    (file.bindings.get(binding)?.framework == Framework::Express)
        .then_some(Child::Router(target, binding))
}

pub(super) fn resolve_mount<'a>(
    (path, mount, site): (&'a PathBuf, &'a MountSite, &ExpressMount),
    facts: &'a HashMap<PathBuf, FileFacts>,
    imports: &mut ImportIndex<'a>,
    resolver: &dyn ImportResolution,
    mounts: &mut Vec<ResolvedMount>,
    warn: &mut impl FnMut(&Path, usize, &str),
) {
    let Some(child) = child(path, &mount.child, site.factory, facts, imports, resolver) else {
        if !facts[path].evidence_only {
            warn(path, site.line, "Cannot resolve Express child router");
        }
        return;
    };
    let Child::Router(target, binding) = child else {
        return;
    };
    let prefix = mount.prefix.clone().or_else(|| {
        imported_path(
            path,
            site.imported_prefix.as_ref()?,
            facts,
            imports,
            resolver,
        )
    });
    if prefix.is_none() && !facts[target].evidence_only {
        warn(path, site.line, "Cannot resolve Express mount prefix");
    }
    mounts.push(ResolvedMount {
        parent_file: path.clone(),
        parent: mount.parent.clone(),
        child_file: target.to_path_buf(),
        child: binding.to_owned(),
        prefix,
        hono: false,
    });
}
