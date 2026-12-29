use super::{
    import_bindings, shared, top_level_function_bodies, Ctx, ImportBinding, ProjectList, Scope,
};
use super::{imported_reexport, named_export_object, sourced_reexport, star_barrel_sources};
use anyhow::Result;
use oxc_ast::ast::Program;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn imported_project_options(
    import: &ImportBinding,
    base_path: &Path,
    ctx: &mut Ctx<'_, '_>,
    scope: Scope,
    from_spread: bool,
) -> Result<Option<ProjectList>> {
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
                exported_project_options(
                    program,
                    source,
                    import.imported.as_str(),
                    &path,
                    ctx,
                    scope,
                    from_spread,
                )
            },
        )
        .and_then(|options| options),
    };
    ctx.seen.remove(&path);
    result
}

fn exported_project_options(
    program: &Program<'_>,
    source: &str,
    exported: &str,
    path: &Path,
    parent: &mut Ctx<'_, '_>,
    scope: Scope,
    from_spread: bool,
) -> Result<Option<ProjectList>> {
    let bindings = shared::top_level_object_bindings(program);
    let object = if exported == "default" {
        shared::default_export_object(program, &bindings)
            .or_else(|| named_export_object(program, exported, &bindings))
    } else {
        named_export_object(program, exported, &bindings)
    };
    let Some(object) = object else {
        if let Some(import) = sourced_reexport(program, exported) {
            return imported_project_options(&import, path, parent, scope, from_spread);
        }
        if let Some(import) = imported_reexport(program, exported) {
            return imported_project_options(&import, path, parent, scope, from_spread);
        }
        for source in star_barrel_sources(program) {
            let b = ImportBinding {
                source: source.to_string(),
                imported: exported.to_string(),
            };
            if let Some(r) = imported_project_options(&b, path, parent, scope, from_spread)? {
                return Ok(Some(r));
            }
        }
        return Ok(None);
    };
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut ctx = Ctx {
        project_base: parent.project_base.clone(),
        test_scope: parent.test_scope,
        source,
        bindings,
        module: None,
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver: parent.resolver,
        path,
        seen: parent.seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
        reassigned: crate::integration_tests::test_config::shared::reassigned_program_names(
            program,
        ),
    };
    super::project_options_in(object, &mut ctx, scope, from_spread)
}
