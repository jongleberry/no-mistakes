use super::{child, express, warnings, FileFacts, ImportResolution, Path, PathBuf, ResolvedMount};
use crate::server_routes::model::FileFactsMap;

type PendingWarning<'a> = (&'a Path, usize, &'static str, Option<PathBuf>);

// Forwarding warnings need the complete mount graph to identify selected descendants.
fn collect_commonjs<'a>(
    path: &'a Path,
    file: &FileFacts,
    facts: &FileFactsMap,
    resolver: &dyn ImportResolution,
    mounts: &mut Vec<ResolvedMount>,
    unresolved: &mut Vec<PendingWarning<'a>>,
) {
    for mount in &file.commonjs_mounts {
        let target = resolver.resolve(&mount.source, path);
        let module = target.as_ref().and_then(|path| facts.get(path));
        if module.is_some_and(|file| file.commonjs_middleware) {
            continue;
        }
        let child = module.and_then(child::commonjs_export);
        // An unproven first argument may be a path. Attach the prefix
        // warning to its affected children, even under a child filter.
        if mount.candidate_prefix
            && child.is_none()
            && !module.is_some_and(|m| m.commonjs_forwards.is_some())
        {
            continue;
        }
        let prefix = if let Some(source) = &mount.required_prefix {
            child::pathless_require(source, path, facts, resolver).then_some("")
        } else {
            mount.prefix.as_deref()
        };
        let (Some(child_file), Some(child), Some(mount_path)) = (&target, child, prefix) else {
            let message = match prefix {
                None => "Cannot resolve CommonJS mount prefix",
                Some(_) => "Cannot resolve CommonJS router export",
            };
            unresolved.push((path, mount.line, message, target));
            continue;
        };
        mounts.push(ResolvedMount {
            parent_file: path.to_path_buf(),
            parent: mount.parent.clone(),
            child_file: child_file.clone(),
            child,
            prefix: Some(mount_path.to_owned()),
            requires_parent: false,
        });
    }
}

pub(in crate::server_routes) fn resolve_mounts_with_resolver<'a>(
    facts: &'a FileFactsMap,
    imports: &mut crate::server_routes::hono_imports::ImportIndex<'a>,
    resolver: &dyn ImportResolution,
    mut warn: impl FnMut(&Path, usize, &str),
) -> Vec<ResolvedMount> {
    let mut mounts = Vec::new();
    let visited = crate::server_routes::hono_imports::resolve_mounts(
        imports,
        facts,
        resolver,
        |path, line| warn(path, line, "Cannot resolve Hono child app"),
        &mut mounts,
    );
    let mut unresolved = Vec::new();
    let mut express_warnings = Vec::new();
    for (path, file) in facts {
        collect_commonjs(path, file, facts, resolver, &mut mounts, &mut unresolved);
        for (index, mount) in file.mounts.iter().enumerate() {
            if let Some(site) = file.express_mounts.get(&index) {
                let input = (path, mount, site);
                let first = mounts.len();
                let diagnostic =
                    express::resolve_mount(input, facts, imports, resolver, &mut mounts);
                if let Some(message) = diagnostic {
                    express_warnings.push((path, site.line, message, first..mounts.len()));
                }
                continue;
            }
            if visited.contains(&(path, index))
                || (file.evidence_only && !file.bindings.contains_key(&mount.child))
            {
                continue;
            }
            if let Some((child_file, child)) =
                child::resolve_child(path, file, &mount.child, facts, resolver)
            {
                mounts.push(ResolvedMount {
                    parent_file: path.clone(),
                    parent: mount.parent.clone(),
                    child_file,
                    child,
                    prefix: mount.prefix.clone(),
                    requires_parent: false,
                });
            }
        }
    }
    if unresolved.is_empty()
        && express_warnings.is_empty()
        && facts
            .values()
            .all(|file| file.dynamic_mount_lines.is_empty())
    {
        return mounts;
    }
    let selected = warnings::Selection::new(facts, &mounts);
    for (path, line, message, target) in unresolved {
        if !facts[path].evidence_only || selected.forwarded(target, facts, resolver) {
            warn(path, line, message);
        }
    }
    for (path, file) in facts {
        if !file.evidence_only || selected.orphan {
            for line in &file.dynamic_mount_lines {
                warn(path, *line, "Cannot resolve CommonJS mount source");
            }
        }
    }
    for (path, line, message, range) in express_warnings {
        if !facts[path].evidence_only || mounts[range].iter().any(|mount| selected.reaches(mount)) {
            warn(path, line, message);
        }
    }
    mounts
}
