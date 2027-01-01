use super::{read_request_source, with_program, with_program_ctx, Ctx, MAX_DEPTH};
use crate::codebase::ts_resolver::ImportResolution;
use crate::integration_tests::test_config::shared_project_arrays::sourced_reexport;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Follow an imported binding through barrel re-exports (`export { x } from './y'`
/// and `import { x } from './y'; export { x };`) to the defining module.
pub(super) fn with_imported_symbol(
    local_name: &str,
    ctx: &Ctx<'_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    run: impl FnOnce(&str, &Ctx<'_, '_>, &mut BTreeSet<(PathBuf, String)>),
) {
    let Some(binding) = ctx.imports.get(local_name) else {
        return;
    };
    let Some(path) = ctx.resolver.resolve(&binding.source, ctx.path) else {
        return;
    };
    follow_export(
        path,
        binding.imported.clone(),
        ctx.resolver,
        depth,
        visited,
        run,
    );
}

fn follow_export(
    mut path: PathBuf,
    mut name: String,
    resolver: &dyn ImportResolution,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    run: impl FnOnce(&str, &Ctx<'_, '_>, &mut BTreeSet<(PathBuf, String)>),
) {
    let mut run = Some(run);
    for _ in depth..MAX_DEPTH {
        if !visited.insert((path.clone(), name.clone())) {
            return;
        }
        let Ok(source) = read_request_source(&path) else {
            return;
        };
        let mut next = None;
        let _ = with_program(&path, &source, |program, source| {
            if let Some(binding) = sourced_reexport(program, &name) {
                next = resolver
                    .resolve(&binding.source, &path)
                    .map(|target| (target, binding.imported));
                return;
            }
            let _ = with_program_ctx(program, source, &path, resolver, |local| {
                if local.functions.contains_key(name.as_str())
                    || local.bindings.contains_key(name.as_str())
                {
                    if let Some(f) = run.take() {
                        f(&name, local, visited);
                    }
                } else if let Some(binding) = local.imports.get(name.as_str()) {
                    next = resolver
                        .resolve(&binding.source, &path)
                        .map(|target| (target, binding.imported.clone()));
                }
                Ok(())
            });
        });
        match next {
            Some((target, exported)) => {
                path = target;
                name = exported;
            }
            None => return,
        }
    }
}
