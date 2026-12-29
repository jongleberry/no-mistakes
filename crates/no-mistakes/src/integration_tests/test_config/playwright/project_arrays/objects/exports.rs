use super::super::root_spreads::{
    imported_reexport, named_export_object, shadows_star, sourced_reexport,
};
use super::super::{
    import_bindings, shared, top_level_function_bodies, Ctx, ImportBinding, Options,
};
use anyhow::Result;
use oxc_ast::ast::Statement;
use std::collections::BTreeSet;
use std::path::Path;

pub(in super::super) fn imported_object_options(
    import: &ImportBinding,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    imported_object_options_from(import, ctx.path, ctx)
}

fn imported_object_options_from(
    import: &ImportBinding,
    base_path: &Path,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    let Some(path) = ctx.resolver.resolve(&import.source, base_path) else {
        return Ok(None);
    };
    if !ctx.seen.insert(path.clone()) {
        return Ok(None);
    }
    let result = match crate::integration_tests::runner_config::read_request_source(&path) {
        Err(_) => Ok(None),
        Ok(source) => crate::integration_tests::runner_config::with_program(
            &path,
            &source,
            |program, source| {
                exported_object_options(program, source, import.imported.as_str(), &path, ctx)
            },
        )
        .and_then(|options| options),
    };
    ctx.seen.remove(&path);
    result
}

fn exported_object_options(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    exported: &str,
    path: &Path,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    if let Some(import) = sourced_reexport(program, exported) {
        return imported_object_options_from(&import, path, ctx);
    }
    let mut bindings = shared::top_level_object_bindings(program);
    let reassigned =
        crate::integration_tests::test_config::shared_project_arrays::written_binding_names(
            program, &bindings,
        );
    crate::playwright::playwright_config::exclude_written(program, &mut bindings);
    let object = (exported == "default")
        .then(|| shared::default_export_object(program, &bindings))
        .flatten()
        .or_else(|| named_export_object(program, exported, &bindings));
    if let Some(object) = object {
        let mut local_seen = BTreeSet::new();
        let mut object_seen = BTreeSet::new();
        let mut child = Ctx {
            project_base: None,
            test_scope: Default::default(),
            source,
            bindings,
            module: None,
            functions: top_level_function_bodies(program),
            imports: import_bindings(program),
            resolver: ctx.resolver,
            path,
            seen: ctx.seen,
            local_seen: &mut local_seen,
            object_seen: &mut object_seen,
            reassigned,
        };
        return match super::project_object_options(object, &mut child) {
            Ok(options) => Ok(Some(options)),
            Err(_) => Ok(None),
        };
    }
    if let Some(import) = imported_reexport(program, exported) {
        return imported_object_options_from(&import, path, ctx);
    }
    if shadows_star(program, exported) {
        return Ok(None);
    }
    let mut resolved = None;
    for statement in &program.body {
        let Statement::ExportAllDeclaration(export) = statement else {
            continue;
        };
        if export.exported.is_some() || export.export_kind.is_type() {
            continue;
        }
        let source = crate::ast::js_literal(&export.source).into_owned();
        let options = imported_object_options_from(
            &ImportBinding {
                source,
                imported: exported.to_string(),
            },
            path,
            ctx,
        );
        let options = options?;
        let Some(options) = options else {
            continue;
        };
        if resolved.is_some() {
            return Ok(None);
        }
        resolved = Some(options);
    }
    Ok(resolved)
}
