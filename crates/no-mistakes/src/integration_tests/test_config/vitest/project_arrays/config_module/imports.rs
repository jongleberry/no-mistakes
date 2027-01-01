use super::super::imports::{import_bindings, ImportBinding};
use super::exports::{self, Export};
use super::{
    callback, obscure_deadlines, read, read_name, shared, Config, Ctx, Scope, Unstable, Want,
};
use crate::integration_tests::runner_config::{read_request_source, with_program};
use crate::integration_tests::test_config::shared_project_arrays::top_level_function_bodies;
use anyhow::Result;
use oxc_ast::ast::Program;
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;

pub(super) fn imported(
    import: &ImportBinding,
    span: Span,
    want: Want,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let config = match lookup(import, want, scope, ctx) {
        Err(_) if scope.lenient => None,
        config => config?,
    };
    let mut config = config.unwrap_or_else(|| Config::unread(span));
    // Report the import in the config the user runs, not a line of the other file.
    config.gap = config.gap.map(|_| span.start);
    config.plain_callback = false;
    Ok(config)
}

/// `None` when the module cannot be read or has no such export.
fn lookup(
    import: &ImportBinding,
    want: Want,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Config>> {
    let Some(path) = ctx.resolver.resolve(&import.source, ctx.path) else {
        return Ok(None);
    };
    if !ctx.seen.insert(path.clone()) {
        return Ok(None);
    }
    let result = match read_request_source(&path) {
        Err(_) => Ok(None),
        Ok(source) => with_program(&path, &source, |program, source| {
            let mut nested = Ctx {
                project_base: ctx.project_base.clone(),
                test_scope: Default::default(),
                source,
                bindings: shared::top_level_object_bindings(program),
                module: None,
                functions: top_level_function_bodies(program),
                imports: import_bindings(program),
                resolver: ctx.resolver,
                path: &path,
                seen: ctx.seen,
                local_seen: &mut BTreeSet::new(),
                object_seen: &mut BTreeSet::new(),
                reassigned: shared::reassigned_program_names(program),
            };
            let scope = Scope {
                program: Some(program),
                projects: scope.projects,
                argument: scope.argument,
                unstable: &Unstable::default(),
                lenient: scope.lenient,
            };
            exported(program, &import.imported, want, scope, &mut nested)
        })
        .and_then(|config| config),
    };
    ctx.seen.remove(&path);
    let mut config = result?;
    if let Some(config) = &mut config {
        // A mapped config resolves project paths from its mapped folder. Without
        // a mapping, the imported file may have used a different directory.
        let moved = ctx.project_base.is_none() && path.parent() != ctx.path.parent();
        let projects = &config.projects;
        if moved
            && projects.explicit
            && (projects.options.is_empty()
                || projects.options.iter().any(|item| item.standalone_config))
        {
            config.mark_incomplete(0);
        }
    }
    Ok(config)
}

pub(super) fn exported(
    program: &Program<'_>,
    name: &str,
    want: Want,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Config>> {
    let unstable = &Unstable::for_config(program, ctx);
    ctx.reassigned.extend(unstable.changed_imports(ctx));
    if scope.lenient {
        unstable.forget(ctx);
    }
    let scope = Scope { unstable, ..scope };
    let config = match exports::find(program, name) {
        Some(Export::Value(value)) => read(value, want, scope, ctx)?,
        Some(Export::CommonJs(value)) => {
            let mut config = read(value, want, scope, ctx)?;
            obscure_deadlines(&mut config.options, value.span(), ctx);
            if scope.unstable.contains("module") {
                config.mark_incomplete(value.span().start);
            }
            config
        }
        Some(Export::Function(function)) if want != Want::Object => {
            callback::read_function(function, scope, ctx)?
        }
        Some(Export::Function(function)) => Config::unread(function.span),
        Some(Export::Local(local, span)) => read_name(&local, span, want, scope, ctx)?,
        Some(Export::From(import, span)) => imported(&import, span, want, scope, ctx)?,
        None => return star_exported(program, name, want, scope, ctx),
    };
    Ok(Some(config))
}

fn star_exported(
    program: &Program<'_>,
    name: &str,
    want: Want,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Config>> {
    let mut found = None;
    for source in exports::star_sources(program) {
        if name == "default" {
            break;
        }
        let import = ImportBinding {
            source,
            imported: name.to_owned(),
        };
        let Some(config) = lookup(&import, want, scope, ctx)? else {
            continue;
        };
        // Two modules export the name, so neither one is proven.
        if found.is_some() {
            return Ok(None);
        }
        found = Some(config);
    }
    Ok(found)
}
